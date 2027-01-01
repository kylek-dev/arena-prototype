import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, render, screen } from "@testing-library/react";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { bind, chord } from "../../web/src/domain/bindings/model";
import { initial } from "../../web/src/domain/preferences/schema";
import { preferences, updateConfig, persistence, config } from "../../web/src/state/config";
import {
  customLobbyVisible,
  engine,
  error,
  focus,
  heldSlots,
  interaction,
  scoreboardVisible,
} from "../../web/src/state/session";
import { pendingBinding } from "../../web/src/state/binding-capture";
import { installInput } from "../../web/src/runtime/input-router";
import { activateSlot, dispatch, input } from "../../web/src/runtime/commands";
import { snapshot } from "./fixtures";
import { SPELLS } from "../../web/src/generated/spells.js";

/** Pulse's cast code: its spell index + 1 (ADR 0093). */
const PULSE = SPELLS.find((spell) => spell.id === "pulse")!.index + 1;

let router: ReturnType<typeof installInput>;
let canvas: HTMLCanvasElement;
function key(code: string, options: KeyboardEventInit = {}) {
  const event = new KeyboardEvent("keydown", { code, bubbles: true, cancelable: true, ...options });
  window.dispatchEvent(event);
  return event;
}
function release(code: string) {
  window.dispatchEvent(new KeyboardEvent("keyup", { code }));
}

beforeEach(() => {
  document.body.innerHTML =
    '<canvas tabindex="0"></canvas><button id="menu-access">Menu</button><button id="hud">HUD button</button><input />';
  canvas = document.querySelector("canvas")!;
  preferences.set(initial());
  engine.set(snapshot());
  error.set("");
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  pendingBinding.set(null);
  focus.set(null);
  input.cancel();
  router = installInput(canvas, () => {});
  canvas.focus();
});

afterEach(() => {
  cleanup();
  router.dispose();
  clearTimeout(persistence.timer);
});

describe("production input routing", () => {
  it("never selects the whole page with Ctrl+A, but leaves it to text fields", () => {
    // While loading too: the highlight stayed over the game (2026-12-12).
    engine.set(null);
    expect(key("KeyA", { ctrlKey: true }).defaultPrevented).toBe(true);
    expect(key("KeyA", { metaKey: true }).defaultPrevented).toBe(true);
    const field = document.querySelector("input")!;
    field.focus();
    expect(key("KeyA", { ctrlKey: true }).defaultPrevented).toBe(false);
  });

  it("toggles nameplates once, supports remapping, and respects typing but not an open menu", () => {
    key("KeyW");
    key("KeyV");
    expect(config().nameplates).toEqual({ enemy: false, friendly: true });
    expect(router.sample()[1]).toBe(-1);
    key("KeyV", { repeat: true });
    expect(config().nameplates.enemy).toBe(false);
    release("KeyV");
    key("KeyV", { shiftKey: true });
    expect(config().nameplates.friendly).toBe(false);
    expect(router.sample()[1]).toBe(-1);
    release("KeyW");
    release("KeyV");
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "toggleEnemyNameplates", 0, chord({ code: "KeyN" })),
    }));
    key("KeyN");
    expect(config().nameplates.enemy).toBe(true);
    release("KeyN");
    document.querySelector("input")!.focus();
    key("KeyN");
    expect(config().nameplates.enemy).toBe(true);
    canvas.focus();
    interaction.set({ ...interaction.get(), panel: "menu" });
    key("KeyN");
    expect(config().nameplates.enemy).toBe(false);
  });
  it("lets window sliders own input without blocking gameplay after canvas refocus", () => {
    render(
      <aside data-keyboard-owner="true">
        <input type="range" aria-label="A window slider" />
      </aside>,
    );
    key("KeyW");
    expect(router.sample()[1]).toBe(-1);
    act(() => screen.getByRole("slider", { name: "A window slider" }).focus());
    expect(router.sample()[1]).toBe(0);
    key("Digit1");
    key("KeyW");
    const values = router.sample();
    expect(values[1]).toBe(0);
    expect(values[2]).toBe(0);
    release("Digit1");
    release("KeyW");
    canvas.focus();
    key("KeyW");
    expect(router.sample()[1]).toBe(-1);
  });
  it("routes a remappable one-shot jump and suppresses it during typing, not menus", () => {
    expect(key("Space").defaultPrevented).toBe(true);
    expect(router.sample()[14]).toBe(1);
    expect(router.sample()[14]).toBe(0);
    key("Space", { repeat: true });
    expect(router.sample()[14]).toBe(0);
    release("Space");
    updateConfig((c) => ({ ...c, bindings: bind(c.bindings, "jump", 0, chord({ code: "KeyJ" })) }));
    key("Space");
    expect(router.sample()[14]).toBe(0);
    key("KeyJ");
    expect(router.sample()[14]).toBe(1);
    release("KeyJ");
    key("KeyJ");
    window.dispatchEvent(new Event("blur"));
    expect(router.sample()[14]).toBe(0);
    document.querySelector("input")!.focus();
    key("KeyJ");
    expect(router.sample()[14]).toBe(0);
    canvas.focus();
    release("KeyJ");
    interaction.set({ ...interaction.get(), panel: "menu" });
    key("KeyJ");
    expect(router.sample()[14]).toBe(1);
  });
  it("toggles remappable autorun, cancels it with forward/back, and clears it on blur", () => {
    expect(key("NumLock").defaultPrevented).toBe(true);
    release("NumLock");
    expect(router.sample()[1]).toBe(-1);
    expect(router.sample()[1]).toBe(-1);
    key("KeyA");
    expect(router.sample().slice(0, 2)).toEqual([-1, -1]);
    release("KeyA");
    key("NumLock", { repeat: true });
    expect(router.sample()[1]).toBe(-1);
    key("NumLock");
    release("NumLock");
    expect(router.sample()[1]).toBe(0);
    key("Backquote");
    release("Backquote");
    expect(router.sample()[1]).toBe(-1);
    key("KeyS");
    expect(router.sample()[1]).toBe(1);
    release("KeyS");
    expect(router.sample()[1]).toBe(0);
    key("NumLock");
    release("NumLock");
    key("KeyW");
    release("KeyW");
    expect(router.sample()[1]).toBe(0);
    key("NumLock");
    release("NumLock");
    window.dispatchEvent(new Event("blur"));
    expect(router.sample()[1]).toBe(0);
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "autorun", 0, chord({ code: "KeyQ" })),
    }));
    key("KeyQ");
    expect(router.sample()[1]).toBe(-1);
    release("KeyQ");
    // A menu leaves it running; the layout editor stops it.
    interaction.set({ ...interaction.get(), panel: "menu" });
    expect(router.sample()[1]).toBe(-1);
    interaction.set({ ...interaction.get(), panel: null, layout: true });
    expect(router.sample()[1]).toBe(0);
    key("KeyQ");
    expect(router.sample()[1]).toBe(0);
  });
  it("highlights only the bound slot while held, even when casting is rejected or empty", () => {
    render(
      <Tooltip.Provider>
        <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
        <ActionSlot slot={{ id: "bar-1-s5", ability: null }} number={5} />
      </Tooltip.Provider>,
    );
    const slot = screen.getByRole("button", { name: "Slot 1 Pulse" });
    const empty = screen.getByRole("button", { name: "Slot 5 empty" });
    for (const state of [snapshot(), snapshot({ cooldown: 0.5 }), snapshot({ selected: false })]) {
      act(() => {
        engine.set(state);
        key("Digit1");
      });
      expect(slot.classList.contains("key-held")).toBe(true);
      expect(empty.classList.contains("key-held")).toBe(false);
      act(() => {
        key("Digit1", { repeat: true });
        release("KeyZ");
      });
      expect(slot.classList.contains("key-held")).toBe(true);
      act(() => release("Digit1"));
      expect(slot.classList.contains("key-held")).toBe(false);
    }
    act(() => {
      updateConfig((c) => ({
        ...c,
        bindings: bind(c.bindings, "slot:bar-1-s5", 0, chord({ code: "Digit5" })),
      }));
      key("Digit5");
    });
    expect(empty.classList.contains("key-held")).toBe(true);
    act(() => release("Digit5"));
    expect(empty.classList.contains("key-held")).toBe(false);
  });

  it("preserves alternate slot holds and clears highlights on cancellation and modifier release", () => {
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "slot:bar-1-s1", 1, chord({ code: "KeyE", shiftKey: true })),
    }));
    key("Digit1");
    key("KeyE", { shiftKey: true });
    release("Digit1");
    expect(heldSlots.get().has("bar-1-s1")).toBe(true);
    release("ShiftLeft");
    expect(heldSlots.get().size).toBe(0);
    key("Digit1");
    window.dispatchEvent(new Event("blur"));
    expect(heldSlots.get().size).toBe(0);
    key("Digit1");
    updateConfig((c) => ({ ...c, bars: [...c.bars] }));
    expect(heldSlots.get().size).toBe(0);
    key("Digit1");
    document.querySelector("input")!.focus();
    expect(heldSlots.get().size).toBe(0);
    key("Digit1");
    expect(heldSlots.get().size).toBe(0);
    canvas.focus();
    interaction.set({ ...interaction.get(), quick: true });
    key("Digit1");
    expect(heldSlots.get().size).toBe(0);
  });

  it("maps movement, alternate bindings and unrelated releases to the existing ABI", () => {
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "forward", 1, chord({ code: "ArrowUp" })),
    }));
    key("KeyW");
    key("ArrowUp");
    release("KeyW");
    release("KeyD");
    expect(router.sample()[1]).toBe(-1);
    release("ArrowUp");
    expect(router.sample()[1]).toBe(0);
  });

  it("drains one-shot intent, ignores repeats and consumes repeated Tab", () => {
    key("Digit1");
    expect(router.sample()[19]).toBe(PULSE);
    key("Digit1", { repeat: true });
    expect(router.sample()[19]).toBe(0);
    expect(key("Tab", { repeat: true }).defaultPrevented).toBe(true);
  });

  it("practice reset clears held movement and loading cannot submit gameplay", () => {
    key("KeyW");
    key("KeyR");
    expect(router.sample().slice(0, 6)).toEqual([0, 0, 0, 0, 0, 1]);
    release("KeyW");
    release("KeyR");
    engine.set(snapshot({ character: { status: "loading" } }));
    key("KeyW");
    key("Digit1");
    key("Tab");
    expect(router.sample().slice(0, 6)).toEqual([0, 0, 0, 0, 0, 0]);
  });

  it("casts from bound mouse buttons and wheel turns; unbound, the wheel still zooms", () => {
    vi.useFakeTimers();
    render(
      <Tooltip.Provider>
        <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      </Tooltip.Provider>,
    );
    const slot = screen.getByRole("button", { name: "Slot 1 Pulse" });
    const button = (type: string, which: number, target: EventTarget = canvas) => {
      const event = new MouseEvent(type, { button: which, bubbles: true, cancelable: true });
      target.dispatchEvent(event);
      return event;
    };
    const turn = (deltaY: number, options: WheelEventInit = {}) => {
      const event = new WheelEvent("wheel", {
        deltaY,
        bubbles: true,
        cancelable: true,
        ...options,
      });
      canvas.dispatchEvent(event);
      return event;
    };
    // The camera's zoom (pointer.ts) listens on the canvas.
    const zoom = vi.fn();
    canvas.addEventListener("wheel", zoom);
    // Unbound: the middle button does nothing, the wheel zooms.
    expect(button("mousedown", 1).defaultPrevented).toBe(false);
    turn(-100);
    expect(zoom).toHaveBeenCalledTimes(1);
    act(() => {
      updateConfig((c) => ({
        ...c,
        bindings: bind(
          bind(c.bindings, "slot:bar-1-s1", 1, chord({ code: "MouseMiddle" })),
          "jump",
          1,
          chord({ code: "WheelUp" }),
        ),
      }));
    });
    // The middle button holds the slot as a key does.
    act(() => {
      expect(button("mousedown", 1).defaultPrevented).toBe(true);
    });
    expect(slot.classList.contains("key-held")).toBe(true);
    expect(router.sample()[19]).toBe(PULSE);
    act(() => {
      button("mouseup", 1);
    });
    expect(slot.classList.contains("key-held")).toBe(false);
    // Bound, the wheel presses its binding once, not the zoom.
    const jumped = () => router.sample()[14];
    act(() => {
      expect(turn(-100).defaultPrevented).toBe(true);
    });
    expect(zoom).toHaveBeenCalledTimes(1);
    expect(jumped()).toBe(1);
    // A second turn of the same gesture, even after held input is cancelled
    // (a panel opening), waits its time.
    act(() => {
      window.dispatchEvent(new Event("blur"));
      expect(turn(-100).defaultPrevented).toBe(true);
    });
    expect(jumped()).toBe(0);
    act(() => {
      vi.advanceTimersByTime(150);
      turn(-100);
    });
    expect(jumped()).toBe(1);
    // Down is not bound: it zooms.
    turn(100);
    expect(zoom).toHaveBeenCalledTimes(2);
    // Over a window, a bound button is the window's.
    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.append(dialog);
    act(() => {
      expect(button("mousedown", 1, dialog).defaultPrevented).toBe(false);
    });
    expect(slot.classList.contains("key-held")).toBe(false);
    act(() => {
      vi.advanceTimersByTime(200);
    });
    canvas.removeEventListener("wheel", zoom);
    vi.useRealTimers();
  });

  it("the wheel turns an aimed wall instead of pressing its binding", () => {
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "jump", 1, chord({ code: "WheelUp" })),
    }));
    // The engine's listener on the canvas (pointer.ts).
    const passed = vi.fn();
    canvas.addEventListener("wheel", passed);
    const jumps = () => {
      canvas.dispatchEvent(
        new WheelEvent("wheel", { deltaY: -100, bubbles: true, cancelable: true }),
      );
      return router.sample()[14];
    };
    engine.set(snapshot({ aiming: { spell: "ossuary", placeable: true } }));
    expect(jumps()).toBe(0);
    expect(passed).toHaveBeenCalledTimes(1);
    // Aiming a spell without a wall, and once the wall is cast, it presses.
    engine.set(snapshot({ aiming: { spell: "test_ground_blast", placeable: true } }));
    expect(jumps()).toBe(1);
    expect(passed).toHaveBeenCalledTimes(1);
    router.dispose();
    router = installInput(canvas, () => {});
    engine.set(snapshot({ aiming: null }));
    expect(jumps()).toBe(1);
    expect(passed).toHaveBeenCalledTimes(1);
    canvas.removeEventListener("wheel", passed);
  });

  it("the menu's own mouse button closes it", () => {
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "menu", 1, chord({ code: "Mouse4" })),
    }));
    canvas.dispatchEvent(
      new MouseEvent("mousedown", { button: 3, bubbles: true, cancelable: true }),
    );
    expect(interaction.get().panel).toBe("menu");
    canvas.dispatchEvent(new MouseEvent("mouseup", { button: 3, bubbles: true, cancelable: true }));
    canvas.dispatchEvent(
      new MouseEvent("mousedown", { button: 3, bubbles: true, cancelable: true }),
    );
    expect(interaction.get().panel).toBeNull();
  });

  it("capture takes a mouse button or a wheel turn; left and right stay clicks", () => {
    interaction.set({ ...interaction.get(), capture: { action: "clearFocus", entry: 0 } });
    canvas.dispatchEvent(new MouseEvent("mousedown", { button: 0, bubbles: true }));
    expect(interaction.get().capture).not.toBeNull();
    canvas.dispatchEvent(new MouseEvent("mousedown", { button: 3, bubbles: true }));
    expect(config().bindings.clearFocus[0]).toEqual(chord({ code: "Mouse4" }));
    interaction.set({ ...interaction.get(), quick: true, hovered: "bar-1-s1" });
    canvas.dispatchEvent(
      new WheelEvent("wheel", { deltaY: 100, shiftKey: true, bubbles: true, cancelable: true }),
    );
    expect(config().bindings["slot:bar-1-s1"][0]).toEqual(
      chord({ code: "WheelDown", shiftKey: true }),
    );
  });

  it("capture consumes keys before movement, casting, targeting and reset", () => {
    key("KeyW");
    interaction.set({ ...interaction.get(), capture: { action: "clearFocus", entry: 0 } });
    expect(router.sample()[1]).toBe(0);
    key("Digit1");
    expect(pendingBinding.get()?.action).toBe("clearFocus");
    expect(router.sample().slice(0, 6)).toEqual([0, 0, 0, 0, 0, 0]);
    key("Escape");
    expect(pendingBinding.get()).toBeNull();
    key("Escape");
    expect(interaction.get().capture).toBeNull();
    expect(router.sample()[4]).toBe(0);
  });

  it("quick binding is only eligible over a slot and never casts", () => {
    interaction.set({ ...interaction.get(), quick: true });
    key("KeyE");
    expect(preferences.get().profiles[0].config.bindings["slot:bar-1-s1"][0]?.code).toBe("Digit1");
    interaction.set({ ...interaction.get(), hovered: "bar-1-s1" });
    key("KeyE", { shiftKey: true });
    expect(preferences.get().profiles[0].config.bindings["slot:bar-1-s1"][0]).toEqual(
      chord({ code: "KeyE", shiftKey: true }),
    );
    expect(router.sample()[2]).toBe(0);
    dispatch("reset");
    expect(router.sample()[5]).toBe(0);
    key("Escape");
    expect(interaction.get().quick).toBe(false);
  });

  it("typing, a key capture and the layout editor isolate gameplay", () => {
    document.querySelector("input")!.focus();
    key("KeyR");
    key("Digit1");
    expect(router.sample().slice(0, 6)).toEqual([0, 0, 0, 0, 0, 0]);
    canvas.focus();
    for (const mode of [
      { capture: { action: "jump", entry: 0 as const }, layout: false },
      { capture: null, layout: true },
    ]) {
      interaction.set({ ...interaction.get(), ...mode });
      key("KeyW");
      key("Tab");
      expect(router.sample().slice(0, 6)).toEqual([0, 0, 0, 0, 0, 0]);
    }
  });

  it("keeps walking, looking and casting with the game menu, Settings or a window open", () => {
    key("KeyW");
    for (const panel of ["menu", "settings", "spellbook"] as const) {
      interaction.set({ ...interaction.get(), panel });
      expect(router.sample()[1]).toBe(-1);
      key("KeyD");
      expect(router.sample()[0]).toBe(1);
      release("KeyD");
      key("Digit1");
      expect(router.sample()[19]).toBe(PULSE);
      release("Digit1");
    }
    scoreboardVisible.set(true);
    customLobbyVisible.set(true);
    expect(router.sample()[1]).toBe(-1);
    scoreboardVisible.set(false);
    customLobbyVisible.set(false);
    expect(router.sample()[1]).toBe(-1);
  });

  it("a clicked slider or checkbox hands the keys back to the game", async () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    render(
      <>
        <input type="range" aria-label="Scale" />
        <input type="checkbox" aria-label="Option" />
      </>,
    );
    key("KeyW");
    for (const control of [screen.getByLabelText("Scale"), screen.getByLabelText("Option")]) {
      control.dispatchEvent(new Event("pointerdown", { bubbles: true }));
      control.focus();
      await Promise.resolve();
      // Held: a drag keeps its slider, and the player keeps walking.
      expect(document.activeElement).toBe(control);
      expect(router.sample()[1]).toBe(-1);
      control.dispatchEvent(new Event("pointerup", { bubbles: true }));
      control.click();
      await Promise.resolve();
      expect(document.activeElement).toBe(canvas);
    }
  });

  it("a dropdown hands the keys back once its choice is made", async () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    render(
      <select aria-label="Quality">
        <option>Low</option>
        <option>High</option>
      </select>,
    );
    const select = screen.getByLabelText("Quality");
    // Its list is open: keys pick in it.
    let open = true;
    const matches = select.matches.bind(select);
    vi.spyOn(select, "matches").mockImplementation((query: string) =>
      query === ":open" ? open : matches(query),
    );
    select.focus();
    key("KeyW");
    expect(router.sample()[1]).toBe(0);
    release("KeyW");
    // Closed without a choice, the next key is the game's.
    open = false;
    key("KeyD");
    expect(router.sample()[0]).toBe(1);
    release("KeyD");
    select.focus();
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await Promise.resolve();
    expect(document.activeElement).toBe(canvas);
    key("KeyW");
    expect(router.sample()[1]).toBe(-1);
  });

  it("clears held input on blur, binding changes and modifier release", () => {
    key("KeyW");
    window.dispatchEvent(new Event("blur"));
    expect(router.sample()[1]).toBe(0);
    key("KeyW");
    // A setting that is no key or bar changes nothing held.
    updateConfig((c) => ({ ...c, uiScale: 1.1 }));
    expect(router.sample()[1]).toBe(-1);
    updateConfig((c) => ({ ...c, bindings: { ...c.bindings } }));
    expect(router.sample()[1]).toBe(0);
    updateConfig((c) => ({
      ...c,
      bindings: bind(c.bindings, "forward", 1, chord({ code: "KeyE", shiftKey: true })),
    }));
    key("KeyE", { shiftKey: true });
    expect(router.sample()[1]).toBe(-1);
    release("ShiftLeft");
    expect(router.sample()[1]).toBe(0);
  });

  it("an unbound Shift+Tab leaves the canvas and browser shortcuts remain untouched", () => {
    updateConfig((c) => ({ ...c, bindings: bind(c.bindings, "previousTarget", 0, null) }));
    expect(key("Tab", { shiftKey: true }).defaultPrevented).toBe(true);
    expect(document.activeElement?.id).toBe("menu-access");
    canvas.focus();
    expect(key("KeyR", { ctrlKey: true }).defaultPrevented).toBe(false);
    expect(router.sample()[5]).toBe(0);
  });

  it("routes movement after an ordinary HUD button takes focus, without losing held movement", async () => {
    key("KeyW");
    document.getElementById("hud")!.focus();
    expect(router.sample()[1]).toBe(-1);
    await Promise.resolve();
    expect(document.activeElement).toBe(canvas);
    release("KeyW");
    document.getElementById("hud")!.focus();
    key("KeyD");
    expect(document.activeElement).toBe(canvas);
    expect(router.sample()[0]).toBe(1);
  });

  it("does not steal typing focus and restores canvas focus once the field blurs", async () => {
    // jsdom treats blurring the last element as document focus loss. Model a
    // still-focused browser window separately from its active DOM element.
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    key("KeyW");
    const field = document.querySelector("input")!;
    field.focus();
    expect(router.sample()[1]).toBe(0);
    key("Digit1");
    key("KeyR");
    await Promise.resolve();
    expect(document.activeElement).toBe(field);
    expect(router.sample().slice(0, 6)).toEqual([0, 0, 0, 0, 0, 0]);
    field.blur();
    await Promise.resolve();
    expect(document.activeElement).toBe(canvas);
  });

  it("opens the bindable Escape menu rather than clearing the target", () => {
    key("Escape");
    expect(interaction.get().panel).toBe("menu");
    expect(router.sample()[4]).toBe(0);
    release("Escape");
    key("Escape");
    expect(interaction.get().panel).toBeNull();
    release("Escape");
    key("Escape", { shiftKey: true });
    expect(router.sample()[4]).toBe(1);
  });

  it("can remap the menu and assign Escape back from the binding editor", () => {
    updateConfig((c) => ({ ...c, bindings: bind(c.bindings, "menu", 0, chord({ code: "KeyH" })) }));
    key("KeyH");
    expect(interaction.get().panel).toBe("menu");
    release("KeyH");
    key("KeyH");
    expect(interaction.get().panel).toBeNull();
    interaction.set({ ...interaction.get(), capture: { action: "menu", entry: 0 } });
    key("Escape");
    expect(preferences.get().profiles[0].config.bindings.menu[0]?.code).toBe("Escape");
    expect(interaction.get().capture).toBeNull();
  });

  it("allows gameplay with the icon-only spellbook open", () => {
    interaction.set({ ...interaction.get(), panel: "spellbook" });
    key("KeyW");
    key("Digit1");
    const frame = router.sample();
    expect(frame.slice(0, 2)).toEqual([0, -1]);
    expect(frame[19]).toBe(PULSE);
  });

  it("focus remains independent of target and uses current entity state", () => {
    dispatch("setFocus");
    expect(focus.get()).toBe("practice-opponent");
    dispatch("clearTarget");
    expect(router.sample()[4]).toBe(1);
    engine.set(snapshot({ selected: false }));
    dispatch("targetFocus");
    expect(router.sample()[3]).toBe(1);
    dispatch("reset");
    expect(focus.get()).toBeNull();
    expect(router.sample()[5]).toBe(1);
  });

  it("slot click and keyboard use the same assignment and authoritative availability", () => {
    // A caster's attack slot casts its basic spell (ADR 0125).
    activateSlot("bar-1-s1");
    let frame = router.sample();
    expect([frame[2], frame[19]]).toEqual([0, PULSE]);
    // A recharge beyond the cast buffer's reach blocks the press locally.
    engine.set(snapshot({ cooldown: 2 }));
    activateSlot("bar-1-s1");
    key("Digit1");
    expect(router.sample()[19]).toBe(0);
    release("Digit1");
    // No target: the press targets the enemy as Tab does, and casts at it.
    engine.set(snapshot({ selected: false }));
    key("Digit1");
    frame = router.sample();
    expect([frame[3], frame[19]]).toEqual([1, PULSE]);
    release("Digit1");
    // With no living enemy to pick, it is blocked as before.
    engine.set(snapshot({ selected: false, target: { ...snapshot().target, health: 0 } }));
    key("Digit1");
    frame = router.sample();
    expect([frame[3], frame[19]]).toEqual([0, 0]);
    engine.set(snapshot());
    // Another spell's slot is never the attack input.
    activateSlot("bar-1-s2");
    frame = router.sample();
    expect(frame[2]).toBe(0);
    expect(frame[19]).not.toBe(PULSE);
  });

  it("a weapon class's attack slot shows the weapon attack, symbol until its icon is prepared", () => {
    engine.set(snapshot({ playerClass: "test_melee" }));
    render(
      <Tooltip.Provider>
        <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      </Tooltip.Provider>,
    );
    const slot = screen.getByRole("button", { name: "Slot 1 Attack" });
    // The fixture names no painted icon: the crossed-swords symbol.
    expect(slot.querySelector(".weapon-attack")?.textContent).toBe("\u2694\uFE0E");
    expect(slot.querySelector("img")).toBeNull();
    expect(slot.getAttribute("aria-disabled")).toBe("false");
  });

  it("a weapon class's attack slot sends the attack input, not the basic spell (ADR 0125)", () => {
    engine.set(snapshot({ playerClass: "test_melee" }));
    activateSlot("bar-1-s1");
    let frame = router.sample();
    expect([frame[2], frame[19]]).toEqual([1, 0]);
    // The engine's status refuses it: nothing is sent.
    engine.set(snapshot({ playerClass: "test_melee", attackStatus: "No weapon attacks here" }));
    activateSlot("bar-1-s1");
    frame = router.sample();
    expect([frame[2], frame[19]]).toEqual([0, 0]);
  });
});
