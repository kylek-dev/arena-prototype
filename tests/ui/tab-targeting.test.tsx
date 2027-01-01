import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup } from "@testing-library/react";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import type { AbilityId } from "../../web/src/domain/action-bars/model";
import { bind } from "../../web/src/domain/bindings/model";
import { initial } from "../../web/src/domain/preferences/schema";
import { TAB_HOLD_MS, TAB_RANGE_MM } from "../../web/src/domain/units/tab-targeting";
import { activateSlot, dispatch, input } from "../../web/src/runtime/commands";
import { installInput } from "../../web/src/runtime/input-router";
import { config, persistence, preferences, updateConfig } from "../../web/src/state/config";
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

  it("with no enemy in front, targets the nearest one around the player", () => {
    engine.set(placed({ 1: [0, 5000], 3: [0, 8000], 5: [9000, 0] }, null));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(1);
  });

  it("keeps the target when no enemy is in range", () => {
    const far = TAB_RANGE_MM + 1000;
    engine.set(placed({ 1: [0, far], 3: [far, 0], 5: [0, -far] }, null));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(-1);
  });

  it("reaches an enemy in front beyond the longest spell range", () => {
    engine.set(placed({ 1: [0, 5000], 3: [0, -60_000], 5: [9000, 0] }, null));
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(3);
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

  it("never tabs to a pet in front, after the enemy players", () => {
    const base = placed(line, null);
    const s = adaptSnapshot({
      ...snapshot(),
      camera: { yaw: 0, pitch: 1, distance: 5 },
      maxHealth: 100,
      teamSize: 3,
      // The last enemy player in front is targeted: the next is the first
      // player again, never the pet.
      selectedActor: 3,
      selected: true,
      selectedPlayer: false,
      roster: base.roster,
      summons: [
        {
          actor: 7,
          tag: "Summon7",
          kind: "test_ghoul",
          owner: 1,
          x: 0,
          z: -2000,
          health: 6000,
          maxHealth: 6000,
          order: "Attack",
          companion: false,
          regrowMs: 0,
          untargetable: false,
          auras: [],
        },
      ],
    });
    expect(s.summons?.length).toBe(1);
    engine.set(s);
    dispatch("nextTarget");
    expect(input.readInput()[17]).toBe(1);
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

describe("a harmful spell pressed without an enemy targeted", () => {
  /** Puts `ability` in the first slot of the first bar. */
  function slotted(ability: AbilityId) {
    updateConfig((c) => ({
      ...c,
      bars: c.bars.map((bar, index) =>
        index === 0
          ? {
              ...bar,
              slots: bar.slots.map((slot, i) => (i === 0 ? { ...slot, ability } : slot)),
            }
          : bar,
      ),
    }));
    return config().bars[0].slots[0].id;
  }
  const press = (ability: AbilityId) => {
    activateSlot(slotted(ability));
    const frame = input.readInput();
    return { selected: frame[17], cast: frame[19] };
  };

  it.each([
    ["no target", null, []],
    ["a teammate targeted", 2, []],
    ["the player targeted", 0, []],
    ["a dead enemy targeted", 1, [1]],
  ] as const)("with %s, targets the enemy Tab would, then casts", (_, selected, dead) => {
    engine.set(placed(line, selected, 0, [...dead]));
    const { selected: picked, cast } = press("rift_bolt");
    expect(picked).toBe(dead.length ? 3 : 1);
    expect(cast).not.toBe(0);
  });

  it("keeps a living enemy target", () => {
    engine.set(placed(line, 3));
    const { selected, cast } = press("rift_bolt");
    expect(selected).toBe(-1);
    expect(cast).not.toBe(0);
  });

  it.each(["mend", "quicken"] as const)(
    "never targets for a friendly or self spell (%s)",
    (ability) => {
      engine.set(placed(line, null));
      const { selected, cast } = press(ability);
      expect(selected).toBe(-1);
      expect(cast).not.toBe(0);
    },
  );

  it("never targets for a ground spell", () => {
    engine.set({ ...placed(line, null), playerClass: "test_melee" });
    const { selected, cast } = press("test_ground_blast");
    expect(selected).toBe(-1);
    expect(cast).not.toBe(0);
  });

  it("never targets while the spell recharges, and blocks it as before", () => {
    engine.set({ ...placed(line, null), cooldown: 5 });
    const { selected, cast } = press("pulse");
    expect([selected, cast]).toEqual([-1, 0]);
  });
});
