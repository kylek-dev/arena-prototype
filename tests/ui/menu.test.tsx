import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { App } from "../../web/src/app/App";
import { initial } from "../../web/src/domain/preferences/schema";
import { engine, error, focus, interaction, selectedLayout } from "../../web/src/state/session";
import { preferences, persistence, saveMessage, updateConfig } from "../../web/src/state/config";
import { chord } from "../../web/src/domain/bindings/model";
import { pendingBinding } from "../../web/src/state/binding-capture";
import { installInput } from "../../web/src/runtime/input-router";
import { endDrag } from "../../web/src/runtime/spell-drag";
import { snapshot } from "./fixtures";

let router: ReturnType<typeof installInput>;

beforeEach(() => {
  document.body.innerHTML = '<canvas id="arena" tabindex="0"></canvas>';
  preferences.set(initial());
  engine.set(snapshot());
  error.set("");
  focus.set(null);
  saveMessage.set("");
  pendingBinding.set(null);
  selectedLayout.set(null);
  interaction.set({ panel: null, capture: null, quick: false, layout: false, hovered: null });
  endDrag();
  const canvas = document.getElementById("arena") as HTMLCanvasElement;
  router = installInput(canvas, () => {});
  canvas.focus();
});

afterEach(() => {
  router.dispose();
  cleanup();
  clearTimeout(persistence.timer);
});

it("has no top-right toolbar or unlocked warning and opens the menu with Escape", async () => {
  const user = userEvent.setup();
  render(<App />);
  expect(document.querySelector(".topbar")).toBeNull();
  expect(document.querySelector(".assignment-notice")).toBeNull();
  expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
  await user.keyboard("{Escape}");
  expect(screen.getByRole("dialog", { name: "Game menu" })).toBeTruthy();
  expect(screen.getByRole("dialog").classList.contains("window-area-left")).toBe(false);
  expect(router.sample()[4]).toBe(0);
  await user.click(screen.getByRole("button", { name: "Resume" }));
  await waitFor(() => expect(document.activeElement?.id).toBe("arena"));
  await user.keyboard("w");
  expect(interaction.get().panel).toBeNull();
});

it("the menu and Settings never take the keyboard, and play goes on behind them", async () => {
  const user = userEvent.setup();
  render(<App />);
  fireEvent.keyDown(window, { code: "KeyW", key: "w" });
  await user.keyboard("{Escape}");
  const menu = screen.getByRole("dialog", { name: "Game menu" });
  expect(menu.contains(document.activeElement)).toBe(false);
  expect(document.querySelector(".scrim")).toBeNull();
  expect(router.sample()[1]).toBe(-1);
  await user.click(within(menu).getByRole("button", { name: "Settings" }));
  const settings = screen.getByRole("dialog", { name: "Settings" });
  await waitFor(() => expect(document.activeElement?.id).toBe("arena"));
  expect(settings.contains(document.activeElement)).toBe(false);
  expect(router.sample()[1]).toBe(-1);
  // Escape closes Settings alone; the next opens the menu.
  await user.keyboard("{Escape}");
  expect(interaction.get().panel).toBeNull();
  expect(router.sample()[1]).toBe(-1);
});

it("reaches settings from the menu and exposes a configurable menu action", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.keyboard("{Escape}");
  await user.click(screen.getByRole("button", { name: "Settings" }));
  expect(screen.getByRole("dialog", { name: "Settings" })).toBeTruthy();
  expect(screen.getByRole("dialog").classList.contains("window-area-left")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Keybindings" }));
  await user.type(screen.getByLabelText("Search actions"), "menu");
  expect(screen.getByRole("button", { name: "Bind Game menu primary" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Bind Game menu primary" }));
  await user.keyboard("{Escape}");
  expect(interaction.get().capture).toBeNull();
  expect(preferences.get().profiles[0].config.bindings.menu[0]?.code).toBe("Escape");
});

it("reaches the movable direct-selection layout editor from the menu", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.keyboard("{Escape}");
  await user.click(screen.getByRole("button", { name: "Edit layout" }));
  expect(screen.getByRole("complementary", { name: "Layout editor" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Move Layout editor" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Edit focus" }));
  expect(screen.getByText("Selected: Focus frame")).toBeTruthy();
  expect(screen.queryByRole("combobox")).toBeNull();
  // Health, resource and the arena class's second resource (ADR 0094).
  expect(screen.getAllByRole("meter")).toHaveLength(24);
  act(() => {
    interaction.set({ ...interaction.get(), layout: false });
  });
});

it("opens Spells from the launcher's S without taking gameplay focus", async () => {
  const user = userEvent.setup();
  render(<App />);
  // The game menu no longer holds the windows (playtest inbox).
  await user.keyboard("{Escape}");
  const menu = screen.getByRole("dialog", { name: "Game menu" });
  for (const gone of ["Spells", "Customize character", "Reset practice", "Invite friends"])
    expect(within(menu).queryByRole("button", { name: gone }), gone).toBeNull();
  expect(within(menu).queryByRole("region", { name: "Play online" })).toBeNull();
  expect(within(menu).queryByRole("group", { name: "Account" })).toBeNull();
  await user.click(within(menu).getByRole("button", { name: "Resume" }));
  const launcher = screen.getByRole("navigation", { name: "Windows" });
  // One row of icon buttons, only icons (no keys on them), the game menu last.
  const buttons = within(launcher).getAllByRole("button");
  expect(buttons.map((b) => b.textContent)).toEqual(Array(9).fill(""));
  expect(buttons.every((b) => b.querySelector("img.launcher-icon"))).toBe(true);
  expect(buttons.map((b) => b.dataset.menu)).toEqual([
    "play",
    "friends",
    "hub",
    "character",
    "inventory",
    "spells",
    "rites",
    "customize",
    "menu",
  ]);
  await user.click(within(launcher).getByRole("button", { name: "Spells" }));
  await waitFor(() => expect(document.activeElement?.id).toBe("arena"));
  expect(screen.getByRole("dialog", { name: "Spells" })).toBeTruthy();
  // It opens in the window dock at the left middle, like every window.
  expect(screen.getByRole("dialog", { name: "Spells" }).closest(".window-dock")).toBeTruthy();
  expect(screen.queryByRole("dialog", { name: "Spellbook" })).toBeNull();
  const spells = screen.getByRole("group", { name: "Known spells" });
  // The kit, ADR 0064's fourteen effect test spells, ADR 0098's three
  // condition fixtures and the shared Break Free (ADR 0104).
  expect(spells.querySelectorAll("button")).toHaveLength(22);
  expect(spells.querySelector("small")).toBeNull();
  fireEvent.keyDown(document.activeElement!, { code: "KeyW", key: "w" });
  expect(router.sample()[1]).toBe(-1);
  expect(
    screen.getByRole("button", { name: "Pulse spell" }).getAttribute("data-spell-draggable"),
  ).toBe("true");
  expect(screen.queryByRole("combobox")).toBeNull();
});

it("opens Spells with the existing P binding and names it in binding settings", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.keyboard("p");
  expect(screen.getByRole("dialog", { name: "Spells" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Close Spells" }));
  await user.keyboard("o");
  await user.click(screen.getByRole("button", { name: "Keybindings" }));
  await user.type(screen.getByLabelText("Search actions"), "spells");
  expect(screen.getByRole("button", { name: "Bind Spells primary" })).toBeTruthy();
  expect(preferences.get().profiles[0].config.bindings.spellbook[0]?.code).toBe("KeyP");
});

it("opens the Character window with U, from the launcher and from the game menu", async () => {
  const user = userEvent.setup();
  render(<App />);
  expect(preferences.get().profiles[0].config.bindings.character[0]?.code).toBe("KeyU");
  await user.keyboard("u");
  expect(screen.getByRole("dialog", { name: "Character" })).toBeTruthy();
  await user.keyboard("u");
  expect(screen.queryByRole("dialog", { name: "Character" })).toBeNull();
  const launcher = screen.getByRole("navigation", { name: "Windows" });
  await user.click(within(launcher).getByRole("button", { name: "Character" }));
  expect(screen.getByRole("dialog", { name: "Character" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Close Character" }));
  await user.keyboard("{Escape}");
  const menu = screen.getByRole("dialog", { name: "Game menu" });
  await user.click(within(menu).getByRole("button", { name: "Character" }));
  expect(screen.queryByRole("dialog", { name: "Game menu" })).toBeNull();
  expect(screen.getByRole("dialog", { name: "Character" })).toBeTruthy();
  // It is named, and rebindable, in the binding settings.
  await user.click(screen.getByRole("button", { name: "Close Character" }));
  await user.keyboard("o");
  await user.click(screen.getByRole("button", { name: "Keybindings" }));
  await user.type(screen.getByLabelText("Search actions"), "character");
  expect(screen.getByRole("button", { name: "Bind Character primary" })).toBeTruthy();
});

it("stops the current cast with Escape before closing or opening anything", async () => {
  let now = 10_000;
  vi.spyOn(performance, "now").mockImplementation(() => now);
  const user = userEvent.setup();
  render(<App />);
  const casting = snapshot({
    player: {
      ...snapshot().player,
      cast: { spell: "rift_bolt", remainingTicks: 30, totalTicks: 45 },
    },
  });
  act(() => engine.set(casting));
  await user.keyboard("{Escape}");
  expect(interaction.get().panel).toBeNull();
  expect(screen.queryByRole("dialog", { name: "Game menu" })).toBeNull();
  expect(router.sample()[21]).toBe(1);

  // A fast second Escape (server has not confirmed the stop yet) opens the menu.
  now += 100;
  await user.keyboard("{Escape}");
  expect(interaction.get().panel).toBe("menu");
  expect(router.sample()[21]).toBe(0);

  // Still casting later with a panel open: Escape stops the cast, the panel stays.
  now += 1_000;
  act(() => interaction.set({ ...interaction.get(), panel: "settings" }));
  await user.keyboard("{Escape}");
  expect(interaction.get().panel).toBe("settings");
  expect(router.sample()[21]).toBe(1);

  // Not casting: Escape closes the top panel, then opens the menu.
  now += 1_000;
  act(() => engine.set(snapshot()));
  await user.keyboard("{Escape}");
  expect(interaction.get().panel).toBeNull();
  await user.keyboard("{Escape}");
  expect(interaction.get().panel).toBe("menu");
  expect(router.sample()[21]).toBe(0);
});

it("offers a rebindable Stop casting action that cancels a cast", async () => {
  const user = userEvent.setup();
  render(<App />);
  expect(preferences.get().profiles[0].config.bindings.stopCasting).toEqual([null, null]);
  await user.keyboard("{Escape}");
  await user.click(screen.getByRole("button", { name: "Settings" }));
  await user.click(screen.getByRole("button", { name: "Keybindings" }));
  await user.type(screen.getByLabelText("Search actions"), "stop");
  expect(screen.getAllByText("Stop casting").length).toBeGreaterThan(0);
  act(() => {
    interaction.set({ ...interaction.get(), panel: null });
    updateConfig((c) => ({
      ...c,
      bindings: { ...c.bindings, stopCasting: [chord({ code: "KeyX" }), null] },
    }));
    engine.set(
      snapshot({
        player: {
          ...snapshot().player,
          cast: { spell: "mend", remainingTicks: 20, totalTicks: 45 },
        },
      }),
    );
  });
  (document.getElementById("arena") as HTMLCanvasElement).focus();
  await user.keyboard("x");
  expect(router.sample()[21]).toBe(1);
  // Idle: the binding is a harmless no-op.
  act(() => engine.set(snapshot()));
  await user.keyboard("x");
  expect(router.sample()[21]).toBe(0);
});
