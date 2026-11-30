import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup } from "@testing-library/react";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { bind } from "../../web/src/domain/bindings/model";
import { initial } from "../../web/src/domain/preferences/schema";
import { TAB_HOLD_MS } from "../../web/src/domain/units/tab-targeting";
import { dispatch, input } from "../../web/src/runtime/commands";
import { installInput } from "../../web/src/runtime/input-router";
import { persistence, preferences, updateConfig } from "../../web/src/state/config";
import { engine, error, focus, interaction } from "../../web/src/state/session";
import { snapshot, teamSnapshot } from "./fixtures";

/** A 3v3 practice snapshot: the player at the origin; the enemies (actors
 * 1, 3 and 5) where `enemies` puts them (mm); the camera at `yaw`. */
function placed(
  enemies: Record<1 | 3 | 5, [number, number]>,
  selectedActor: number | null,
  yaw = 0,
  dead: number[] = [],
) {
  return adaptSnapshot({
    ...snapshot(),
    camera: { yaw, pitch: 1, distance: 5 },
    maxHealth: 100,
    teamSize: 3,
    selectedActor,
    selected: selectedActor !== null,
    selectedPlayer: selectedActor === 0,
    roster: Array.from({ length: 6 }, (_, actor) => {
      const [x, z] = actor % 2 ? enemies[actor as 1 | 3 | 5] : [0, 0];
      return {
        actor,
        tag:
          actor === 0
            ? "Player"
            : actor % 2 === 0
              ? `Team${actor / 2}`
              : `Opponent${Math.floor(actor / 2) + 1}`,
        x,
        z,
        health: dead.includes(actor) ? 0 : 100,
      };
    }),
  });
}

/** Enemies 5 m and 10 m ahead (actors 1 and 3), and one behind (5). */
const line: Record<1 | 3 | 5, [number, number]> = {
  1: [0, -5000],
  3: [0, -10000],
  5: [0, 5000],
};

function key(code: string, options: KeyboardEventInit = {}) {
  const event = new KeyboardEvent("keydown", { code, bubbles: true, cancelable: true, ...options });
  window.dispatchEvent(event);
  return event;
}
const release = (code: string) => window.dispatchEvent(new KeyboardEvent("keyup", { code }));

beforeEach(() => {
  document.body.innerHTML = '<canvas tabindex="0"></canvas><button id="menu-access">Menu</button>';
  preferences.set(initial());
  error.set("");
  focus.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  input.cancel();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearTimeout(persistence.timer);
});

describe("tab targeting", () => {
  it("Tab targets the nearest enemy in front, then the next; never the one behind", () => {
    engine.set(placed(line, null));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(1);
    engine.set(placed(line, 1));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(3);
    engine.set(placed(line, 3));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(1);
  });

  it("Shift+Tab steps back through the cone", () => {
    engine.set(placed(line, 1));
    dispatch("previousTarget");
    expect(input.readInput()[17]).toBe(3);
  });

  it("turning the camera changes which enemies Tab can reach", () => {
    // Facing +Z (yaw π) only the enemy behind the old view is in front.
    engine.set(placed(line, null, Math.PI));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(5);
  });

  it("keeps the target when no enemy is in front", () => {
    engine.set(placed({ 1: [0, 5000], 3: [0, 8000], 5: [9000, 0] }, null));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(-1);
  });

  it("Shift+Tab is bound by default and no longer leaves the game", () => {
    engine.set(placed(line, 1));
    const canvas = document.querySelector("canvas")!;
    const router = installInput(canvas, () => {});
    try {
      canvas.focus();
      expect(key("Tab", { shiftKey: true }).defaultPrevented).toBe(true);
      expect(document.activeElement).toBe(canvas);
      expect(input.readInput()[17]).toBe(3);
      release("Tab");
      // Unbound, it leaves for the page again.
      updateConfig((c) => ({ ...c, bindings: bind(c.bindings, "previousTarget", 0, null) }));
      key("Tab", { shiftKey: true });
      expect(document.activeElement?.id).toBe("menu-access");
    } finally {
      router.dispose();
    }
  });

  it("holding Tab and turning moves the target to the middle; releasing keeps it", () => {
    let now = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    // Actor 1 near and to the side; actor 3 far, almost straight ahead.
    const spread: Record<1 | 3 | 5, [number, number]> = {
      1: [-3000, -4000],
      3: [500, -20000],
      5: [0, 5000],
    };
    engine.set(placed(spread, null));
    const canvas = document.querySelector("canvas")!;
    const router = installInput(canvas, () => {});
    try {
      canvas.focus();
      key("Tab");
      expect(input.readInput()[17]).toBe(1); // a press: the nearest
      engine.set(placed(spread, 1));
      expect(input.readInput()[17]).toBe(-1); // not yet held long enough
      now += TAB_HOLD_MS;
      engine.set(placed(spread, 1, 0.01));
      expect(input.readInput()[17]).toBe(-1); // held, but not turned yet
      engine.set(placed(spread, 1, 0.06));
      expect(input.readInput()[17]).toBe(3); // held and turned: the one in the middle
      // Turning left (towards actor 1) brings it to the middle.
      engine.set(placed(spread, 3, Math.atan2(3000, 4000)));
      expect(input.readInput()[17]).toBe(1);
      release("Tab");
      engine.set(placed(spread, 1, 0));
      expect(input.readInput()[17]).toBe(-1); // released: the target stays
    } finally {
      router.dispose();
    }
  });

  it("a slow press without turning keeps the stepped target", () => {
    let now = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    engine.set(placed(line, 1));
    const canvas = document.querySelector("canvas")!;
    const router = installInput(canvas, () => {});
    try {
      canvas.focus();
      key("Tab");
      expect(input.readInput()[17]).toBe(3);
      now += TAB_HOLD_MS * 4;
      engine.set(placed(line, 3));
      expect(input.readInput()[17]).toBe(-1);
      // Losing the window ends the hold: turning afterwards changes nothing.
      window.dispatchEvent(new Event("blur"));
      engine.set(placed(line, 3, Math.PI));
      expect(input.readInput()[17]).toBe(-1);
    } finally {
      router.dispose();
    }
  });

  it("skips dead enemies", () => {
    engine.set(placed(line, null, 0, [1]));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(3);
  });

  it("without positions (older engines) cycles every enemy both ways", () => {
    engine.set(teamSnapshot(3, 3));
    dispatch("previousTarget");
    expect(input.readInput()[17]).toBe(1);
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(5);
  });

  it("a bound Shift+Tab still leaves the game while the menu key is unbound", () => {
    engine.set(placed(line, 1));
    updateConfig((c) => ({
      ...c,
      bindings: bind(bind(c.bindings, "menu", 0, null), "menu", 1, null),
    }));
    const canvas = document.querySelector("canvas")!;
    const router = installInput(canvas, () => {});
    try {
      canvas.focus();
      key("Tab", { shiftKey: true });
      expect(document.activeElement?.id).toBe("menu-access");
      expect(input.readInput()[17]).toBe(-1);
    } finally {
      router.dispose();
    }
  });
});
