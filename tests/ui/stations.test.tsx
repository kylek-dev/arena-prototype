import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import { App } from "../../web/src/app/App";
import { adaptSnapshot, needsImmediateDelivery } from "../../web/src/bridge/snapshot";
import { initial } from "../../web/src/domain/preferences/schema";
import type { Chord } from "../../web/src/domain/bindings/model";
import { BindingsEditor } from "../../web/src/features/keybindings/BindingsEditor";
import { placeLabel, type StationView } from "../../web/src/domain/stations";
import { input } from "../../web/src/runtime/commands";
import { installPointer } from "../../web/src/runtime/pointer";
import { installInput } from "../../web/src/runtime/input-router";
import { installStations, interactStation } from "../../web/src/runtime/stations";
import { installUnitHover } from "../../web/src/runtime/unit-hover";
import { installWorldCursor } from "../../web/src/runtime/world-cursor";
import { beforeMatch, characterKits, customizerVisible } from "../../web/src/state/appearance";
import { preferences, updateConfig } from "../../web/src/state/config";
import { engine, error, interaction, nameplateScene } from "../../web/src/state/session";
import { forgeWindowVisible } from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { humanKit } from "../domain/kit-fixture";
import { snapshot } from "./fixtures";

const AT = (id: "mirror" | "forge"): StationView => ({
  near: id,
  within: [id],
  hovered: null,
  screen: [500, 300],
});
const AWAY: StationView = { near: null, within: [], hovered: null };
/** The hub about the player, as the engine would publish it. */
const hub = (station: StationView, health = 100) => {
  const s = snapshot();
  return { ...s, hub: true, station, player: { ...s.player, health } };
};
const show = (...at: Parameters<typeof hub>) => act(() => engine.set(hub(...at)));

const chord = (code: string): Chord => ({
  code,
  ctrl: false,
  alt: false,
  shift: false,
  meta: false,
});
let router: ReturnType<typeof installInput>;
let stop: () => void;
let canvas: HTMLCanvasElement;
beforeEach(() => {
  document.body.innerHTML = '<canvas id="arena" tabindex="0"></canvas>';
  preferences.set(initial());
  engine.set(hub(AWAY));
  error.set("");
  beforeMatch.set(false);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  characterKits.set([humanKit()]);
  customizerVisible.set(false);
  forgeWindowVisible.set(false);
  canvas = document.getElementById("arena") as HTMLCanvasElement;
  router = installInput(canvas, () => {});
  const stops = [installStations(), installWorldCursor(canvas), installUnitHover(canvas).dispose];
  stop = () => stops.forEach((end) => end());
  nameplateScene.set(null);
  render(<App />);
  canvas.focus();
});
afterEach(() => {
  stop();
  router.dispose();
  cleanup();
  characterKits.set([]);
  customizerVisible.set(false);
  forgeWindowVisible.set(false);
  engine.set(null);
});

const point = (clientX: number, clientY: number) =>
  act(() => {
    canvas.dispatchEvent(new MouseEvent("mousemove", { clientX, clientY, bubbles: true }));
  });
const prompt = () => document.querySelector(".station-prompt");

it("shows the key and the name of the station faced, and its name alone from afar", () => {
  expect(prompt()).toBeNull();
  show(AT("forge"));
  expect(prompt()?.textContent).toBe("EForge");
  const far: StationView = { near: null, within: [], hovered: "mirror" };
  point(200, 100);
  show(far);
  expect(prompt()?.textContent).toBe("AppearanceToo far away");
  expect(prompt()?.querySelector("kbd")).toBeNull();
  // Turned away from it, in reach: nothing to press.
  show({ near: null, within: ["forge"], hovered: null });
  expect(prompt()).toBeNull();
});

it("stands beside the cursor over a station, else beside the station, never both", () => {
  const at = () => {
    expect(document.querySelectorAll(".station-prompt").length).toBe(1);
    const { left, top } = (prompt() as HTMLElement).style;
    return [Number.parseInt(left), Number.parseInt(top)];
  };
  // Nothing pointed at: beside the near one, wherever the camera shows it.
  show(AT("forge"));
  expect(at()).toEqual([510, 300]);
  act(() => nameplateScene.set(hub({ ...AT("forge"), screen: [620, 310] })));
  expect(at()).toEqual([630, 310]);
  act(() => nameplateScene.set(hub({ ...AT("forge"), screen: null })));
  expect((prompt() as HTMLElement).hidden).toBe(true);
  // Pointed at: beside the cursor, and with it.
  show({ ...AT("forge"), hovered: "forge" });
  point(200, 100);
  expect(at()).toEqual([242, 116]);
  point(300, 100);
  expect(at()).toEqual([342, 116]);
  // Pointing at one that is far while another is near: the one pointed at.
  show({ ...AT("forge"), hovered: "mirror" });
  expect(prompt()?.textContent).toBe("AppearanceToo far away");
  // Turning the camera hides the cursor: back to the near one.
  act(() => nameplateScene.set(hub(AT("forge"))));
  act(() => {
    canvas.dispatchEvent(new MouseEvent("mousedown", { button: 2, buttons: 2, bubbles: true }));
  });
  expect(at()).toEqual([510, 300]);
  expect(prompt()?.textContent).toBe("EForge");
});

it("keeps the label on the screen and off the cursor's art", () => {
  const view = [800, 600] as const;
  expect(placeLabel([100, 100], [120, 40], view, "cursor")).toEqual([142, 96]);
  // No room to the right: left of the tip.
  expect(placeLabel([780, 100], [120, 40], view, "cursor")).toEqual([650, 96]);
  expect(placeLabel([100, 599], [120, 40], view, "cursor")).toEqual([142, 552]);
  expect(placeLabel([900, -50], [120, 40], view, "object")).toEqual([672, 8]);
});

it("lights the cursor over what it can act on", () => {
  const over = (station: StationView, unit: string | null = null) => {
    act(() => engine.set({ ...hub(station), hoveredUnit: unit as never }));
    return canvas.dataset.cursor;
  };
  expect(over(AWAY)).toBeUndefined();
  expect(over({ ...AWAY, hovered: "forge" })).toBe("interact-far");
  expect(over({ near: null, within: ["forge"], hovered: "forge" })).toBe("interact");
  expect(over(AWAY, "Opponent1")).toBe("attack");
  expect(over(AWAY, "Player")).toBeUndefined();
  act(() => characterKits.set([]));
  expect(over({ ...AWAY, hovered: "mirror" })).toBeUndefined();
});

it("opens and closes the forge with the interact key, and closes it with Escape", async () => {
  const user = userEvent.setup();
  await user.keyboard("e");
  expect(forgeWindowVisible.get()).toBe(false);
  show(AT("forge"));
  await user.keyboard("e");
  expect(screen.getByRole("dialog", { name: "Forge" })).toBeTruthy();
  // The window says what the prompt did.
  expect(prompt()).toBeNull();
  await user.keyboard("e");
  expect(forgeWindowVisible.get()).toBe(false);
  await user.keyboard("e");
  await user.keyboard("{Escape}");
  expect(forgeWindowVisible.get()).toBe(false);
  expect(interaction.get().panel).toBeNull();
});

it("never opens a station from a text field", async () => {
  const user = userEvent.setup();
  show(AT("forge"));
  const field = document.body.appendChild(document.createElement("input"));
  await user.type(field, "eee");
  expect(field.value).toBe("eee");
  expect(forgeWindowVisible.get()).toBe(false);
});

it("follows the key as it is bound, and shows the right mouse button with none", async () => {
  const user = userEvent.setup();
  const bind = (...entries: (Chord | null)[]) =>
    act(() =>
      updateConfig((c) => ({
        ...c,
        bindings: { ...c.bindings, interact: [entries[0], entries[1]] },
      })),
    );
  show(AT("forge"));
  bind(chord("KeyG"), null);
  expect(prompt()?.textContent).toBe("GForge");
  await user.keyboard("e");
  expect(forgeWindowVisible.get()).toBe(false);
  await user.keyboard("g");
  expect(forgeWindowVisible.get()).toBe(true);
  await user.keyboard("g");
  // The second entry alone.
  bind(null, chord("KeyH"));
  expect(prompt()?.textContent).toBe("HForge");
  bind(null, null);
  expect(prompt()?.textContent).toBe("Forge");
  expect(screen.getByRole("img", { name: "Right click" })).toBeTruthy();
  await user.keyboard("gh");
  expect(forgeWindowVisible.get()).toBe(false);
});

it("lists Interact in the keybindings", () => {
  render(<BindingsEditor />, { wrapper: TooltipProvider });
  expect(screen.getAllByText("Interact").length).toBeGreaterThan(0);
});

it("opens the station right-clicked in reach, and says when it is too far", () => {
  act(() => interactStation("forge"));
  expect(forgeWindowVisible.get()).toBe(false);
  expect(screen.getByRole("status", { name: "Combat errors" }).textContent).toBe("Too far away");
  // In reach but not faced: a click is enough.
  show({ near: null, within: ["forge", "mirror"], hovered: "forge" });
  expect(canvas.dataset.cursor).toBe("interact");
  act(() => interactStation("forge"));
  expect(forgeWindowVisible.get()).toBe(true);
  act(() => interactStation("mirror"));
  expect(customizerVisible.get()).toBe(true);
  act(() => interactStation("cupboard"));
});

it("turns a right press into a click only when the camera did not turn", () => {
  const press = (travel: number) => {
    const at = { clientX: 200, clientY: 100, button: 2, bubbles: true };
    canvas.dispatchEvent(new MouseEvent("mousedown", { ...at, buttons: 2 }));
    const move = new MouseEvent("mousemove", { ...at, buttons: 2 });
    Object.defineProperties(move, { movementX: { value: travel }, movementY: { value: 0 } });
    document.dispatchEvent(move);
    document.dispatchEvent(new MouseEvent("mouseup", { ...at, buttons: 0 }));
    const click = input.focusClick;
    input.focusClick = null;
    return click;
  };
  const pointer = installPointer(canvas, () => {});
  show(AT("forge"));
  expect(press(1)).toEqual([200, 100]);
  expect(press(40)).toBeNull();
  // A window over it: the press never reaches the canvas, nor while one
  // that blocks play is open.
  act(() => customizerVisible.set(true));
  expect(press(0)).toBeNull();
  pointer.dispose();
});

it("closes what a station opened when the player leaves it, falls or enters a match", () => {
  const leave: [string, () => void][] = [
    ["walked away", () => show(AWAY)],
    ["fell", () => show(AT("forge"), 0)],
    ["entered a match", () => act(() => engine.set(snapshot()))],
  ];
  for (const [how, go] of leave) {
    show({ near: "forge", within: ["forge", "mirror"], hovered: null });
    act(() => interactStation("forge"));
    expect(forgeWindowVisible.get(), how).toBe(true);
    go();
    expect(forgeWindowVisible.get(), how).toBe(false);
    show(AT("mirror"));
    act(() => interactStation("mirror"));
    expect(customizerVisible.get(), how).toBe(true);
    go();
    expect(customizerVisible.get(), how).toBe(false);
  }
});

it("leaves the first creation on the launcher page alone", () => {
  act(() => {
    beforeMatch.set(true);
    customizerVisible.set(true);
    engine.set(snapshot());
  });
  expect(customizerVisible.get()).toBe(true);
  act(() => beforeMatch.set(false));
});

it("offers no mirror while there are no characters to show", () => {
  act(() => characterKits.set([]));
  show(AT("mirror"));
  expect(prompt()).toBeNull();
  act(() => interactStation("mirror"));
  expect(customizerVisible.get()).toBe(false);
});

it("takes stations from a hub's snapshot only, at once, and refuses unknown ones", () => {
  const good = { ...hub(AT("forge")), maxHealth: 100 };
  expect(adaptSnapshot(good).station).toEqual(AT("forge"));
  expect(needsImmediateDelivery(good, hub(AWAY))).toBe(true);
  expect(needsImmediateDelivery(good, hub(AT("forge")))).toBe(false);
  expect(() => adaptSnapshot({ ...good, hub: false })).toThrow("Invalid station state");
  expect(() =>
    adaptSnapshot({ ...good, station: { near: "well", within: ["well"], hovered: null } }),
  ).toThrow("Invalid station state");
});
