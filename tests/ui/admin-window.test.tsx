import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { GameMenu } from "../../web/src/features/menu/GameMenu";
import { typedValue } from "../../web/src/features/admin/parts";
import { WindowDock } from "../../web/src/features/launcher/WindowDock";
import { dispatch } from "../../web/src/runtime/commands";
import type { Queue } from "../../web/src/runtime/matchmaking";
import { diagnosticsVisible } from "../../web/src/runtime/diagnostics";
import { matchQueue } from "../../web/src/state/network";
import { mapEditorVisible, mapWritable } from "../../web/src/state/map-editor";
import { onAdmin, proving, readAdmin } from "../../web/src/state/proving";
import { engine } from "../../web/src/state/session";
import { adminTab, adminWindowVisible } from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { snapshot } from "./fixtures";

const switches = {
  held: false,
  unhurt: false,
  endless: false,
  ready: false,
  pace: 100,
  combat: null,
};
const layers = {
  bodies: false,
  facing: false,
  spell: false,
  sight: false,
  collision: false,
  velocity: false,
  backs: true,
};
const pools = {
  health: 9_000,
  maxHealth: 30_000,
  resources: [{ name: "Momentum", value: 10, max: 100 }],
};
const report = (more = {}) => ({
  zone: true,
  networked: false,
  allowed: true,
  floor: "full",
  paused: false,
  speed: 100,
  placing: null,
  layers,
  shape: null,
  tick: 1200,
  player: { x: 1500, z: -250, height: 0, facing: 90, speed: 0, combat: 0, switches, ...pools },
  unit: null,
  units: [{ actor: 3, name: "Attacker", does: "attack", held: false }],
  cursor: null,
  spell: null,
  ...more,
});
const lists = {
  name: "Proving Ground",
  spots: [{ id: "origin", name: "Origin" }],
  auras: [
    {
      class: "gladiator",
      spell: "x",
      effect: 1,
      name: "Hamper",
      kind: "Speed -50%",
      harmful: true,
      seconds: 8,
    },
  ],
};
const asked = () => JSON.parse(readAdmin() ?? "[]");
const show = () =>
  render(
    <TooltipProvider>
      <WindowDock />
    </TooltipProvider>,
  );

beforeEach(() => {
  mapWritable.set(true);
  engine.set(snapshot());
  adminTab.set("zone");
  adminWindowVisible.set(true);
  readAdmin();
});
afterEach(() => {
  cleanup();
  adminWindowVisible.set(false);
  mapEditorVisible.set(false);
  diagnosticsVisible.set(false);
  mapWritable.set(null);
});

it("is offered to admins and local authors only, from its key and the menu", () => {
  mapWritable.set(false);
  show();
  expect(screen.queryByRole("dialog", { name: "Admin panel" })).toBeNull();
  adminWindowVisible.set(false);
  act(() => dispatch("adminPanel"));
  expect(adminWindowVisible.get()).toBe(false);
  cleanup();
  const menu = render(<GameMenu />);
  expect(screen.queryByRole("button", { name: "Admin panel" })).toBeNull();
  act(() => mapWritable.set(true));
  fireEvent.click(menu.getByRole("button", { name: "Admin panel" }));
  expect(adminWindowVisible.get()).toBe(true);
  for (const moved of ["Map editor", "Toggle diagnostics"])
    expect(menu.queryByRole("button", { name: moved })).toBeNull();
  act(() => dispatch("adminPanel"));
  expect(adminWindowVisible.get()).toBe(false);
});

it("asks for reports only while it is open", () => {
  show();
  expect(asked()).toEqual([{ do: "watch", on: true }]);
  act(() => onAdmin(report({ lists })));
  expect(proving.get()?.tick).toBe(1200);
  act(() => adminWindowVisible.set(false));
  expect(asked()).toEqual([{ do: "watch", on: false }]);
  onAdmin(report());
  expect(proving.get()).toBeNull();
});

it("enters as the hub is left, goes back there, and never leaves a match", () => {
  show();
  act(() => {
    onAdmin(report({ zone: false, networked: true }));
    engine.set({ ...snapshot(), networked: true, hub: true });
  });
  readAdmin();
  fireEvent.click(screen.getByRole("button", { name: "Enter the Proving Ground" }));
  // At once: the engine opens the zone in the frame the hub is gone.
  expect(asked()).toEqual([{ do: "enter" }]);
  // Leaving asks for the hub and keeps the zone until the hub stands.
  const joinHub = vi.fn(() => true);
  matchQueue.set({ joinHub } as unknown as Queue);
  act(() => onAdmin(report()));
  fireEvent.click(screen.getByRole("button", { name: "Leave" }));
  expect(joinHub).toHaveBeenCalledOnce();
  expect(asked()).toEqual([]);
  // Should the hub not answer, a second press ends in the arena.
  fireEvent.click(screen.getByRole("button", { name: "Leave" }));
  expect(joinHub).toHaveBeenCalledOnce();
  expect(asked()).toEqual([{ do: "leave" }]);
  matchQueue.set(null);
  act(() => {
    engine.set({ ...snapshot(), networked: true });
    onAdmin(report({ zone: false, networked: true }));
  });
  expect(
    screen.getByRole("button", { name: "Enter the Proving Ground" }).hasAttribute("disabled"),
  ).toBe(true);
});

it("holds the map editor, which closes the zone, and diagnostics", () => {
  show();
  act(() => onAdmin(report({ lists })));
  readAdmin();
  fireEvent.click(screen.getByRole("button", { name: "Origin" }));
  fireEvent.click(screen.getByRole("button", { name: "Pause" }));
  fireEvent.click(screen.getByRole("button", { name: "Diagnostics" }));
  expect(diagnosticsVisible.get()).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Map editor" }));
  expect(mapEditorVisible.get()).toBe(true);
  expect(asked()).toEqual([
    { do: "spot", id: "origin" },
    { do: "pause", on: true },
    { do: "leave" },
  ]);
});

it("sets the player's switches and a unit's", () => {
  adminTab.set("player");
  show();
  act(() => onAdmin(report({ lists })));
  readAdmin();
  fireEvent.click(screen.getByRole("checkbox", { name: "No cooldowns" }));
  fireEvent.click(screen.getByRole("button", { name: "400%" }));
  fireEvent.click(screen.getByRole("button", { name: "Apply" }));
  expect(asked()).toEqual([
    { do: "cheat", actor: 0, switch: "ready", on: true },
    { do: "pace", percent: 400 },
    { do: "aura", actor: 0, caster: 0, spell: "x", effect: 1 },
  ]);
  const unit = {
    actor: 3,
    name: "Attacker",
    class: "gladiator",
    does: "stand",
    look: "keep",
    practice: true,
    health: 100,
    maxHealth: 100,
    resources: [],
    x: 0,
    z: 0,
    facing: 0,
    distance: 5,
    sight: true,
    faced: true,
    combat: 0,
    gcd: 0,
    swing: 0,
    cast: null,
    cooldowns: [],
    auras: [],
    switches,
  };
  act(() => {
    adminTab.set("units");
    onAdmin(report({ unit }));
  });
  fireEvent.click(screen.getByRole("button", { name: "Cast" }));
  fireEvent.click(screen.getByRole("button", { name: "Face away" }));
  fireEvent.click(screen.getByRole("button", { name: "Remove" }));
  expect(asked()).toEqual([
    { do: "does", actor: 3, does: "cast" },
    { do: "look", actor: 3, look: "away" },
    { do: "remove", actor: 3 },
  ]);
});

it("sets exact health and resources, typed or by share", () => {
  adminTab.set("player");
  show();
  act(() => onAdmin(report({ lists })));
  readAdmin();
  const type = (name: string, value: string) => {
    const field = screen.getByRole("textbox", { name });
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value } });
    fireEvent.keyDown(field, { key: "Enter" });
  };
  type("Health", "12,345");
  type("Momentum", "40%");
  type("Health", "lots");
  expect(asked()).toEqual([
    { do: "health", actor: 0, value: 12_345 },
    { do: "resource", actor: 0, index: 0, value: 40 },
  ]);
  expect(typedValue("99999", 30_000)).toBe(30_000);
  expect(typedValue("-5", 30_000)).toBeNull();
});

it("offers no overlay in a live match", () => {
  adminTab.set("overlays");
  show();
  act(() => onAdmin(report({ zone: false, networked: true, allowed: false })));
  expect(screen.queryByRole("checkbox")).toBeNull();
  act(() => onAdmin(report({})));
  readAdmin();
  fireEvent.click(screen.getByRole("button", { name: "Basic" }));
  expect(asked()).toEqual([{ do: "floor", detail: "basic" }]);
  act(() => onAdmin(report({ zone: false, networked: true })));
  expect(screen.queryByRole("button", { name: "Basic" })).toBeNull();
  expect(screen.getAllByRole("checkbox").length).toBeGreaterThan(3);
});
