import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import * as Tooltip from "@radix-ui/react-tooltip";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { CombatErrors } from "../../web/src/features/combat-errors/CombatErrors";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { defaultConfig, initial, validateConfig } from "../../web/src/domain/preferences/schema";
import { layout } from "../../web/src/domain/layout/model";
import { preferences, updateConfig } from "../../web/src/state/config";
import { PlayerCastBar } from "../../web/src/features/cast-bar/PlayerCastBar";
import { engine, error, focus, interaction, selectedLayout } from "../../web/src/state/session";
import { LayoutSettings } from "../../web/src/features/layout-editor/LayoutSettings";
import { snapshot } from "./fixtures";
import { SPELLS } from "../../web/src/generated/spells.js";
import { activateSlot, dispatch, input } from "../../web/src/runtime/commands";
import {
  beginCast,
  castError,
  clearCastFeedback,
  FACING_AWAY,
  observeCastResult,
  observeSwingFacing,
} from "../../web/src/runtime/cast-feedback";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { openTab } from "./tabs";

beforeEach(() => {
  preferences.set(initial());
  clearCastFeedback();
  input.cancel();
  engine.set(snapshot());
  error.set("");
  focus.set("practice-opponent");
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("gives every live and sample frame separate health and resource bars", () => {
  render(<Frames />);
  for (const role of ["player", "target", "focus", "opponent"]) {
    const health = screen.getByRole("meter", { name: `${role} health` });
    expect(within(health).getByText(role === "player" ? "100/100" : "75/100")).toBeTruthy();
    // No resource reported: a placeholder bar with no number, and no pool
    // size assumed (ADR 0094).
    const resource = screen.getByRole("meter", { name: `${role} resource` });
    expect(within(resource).getByText("—")).toBeTruthy();
    expect(resource.getAttribute("aria-valuenow")).toBe("0");
    expect(resource.getAttribute("aria-valuetext")).toBe("No resource reported");
  }
  expect(screen.queryByText(/Practice opponent|Equalized practice|selected|Defeated/)).toBeNull();
  expect(document.querySelector(".unit-frame .eyebrow")).toBeNull();
  expect(document.querySelector(".unit-frame small")).toBeNull();
  act(() => {
    focus.set(null);
    engine.set(null);
    interaction.set({ ...interaction.get(), layout: true });
  });
  // Health, resource and the arena class's second resource (ADR 0094).
  expect(screen.getAllByRole("meter")).toHaveLength(24);
});

it("renders live unit resources, active cast bars, and lockout badges when present", () => {
  engine.set(
    snapshot({
      maxResource: 100,
      player: {
        ...snapshot().player,
        resource: 65,
        maxResource: 100,
        cast: { spell: "rift_bolt", remainingTicks: 15, totalTicks: 45 },
      },
      target: {
        ...snapshot().target,
        resource: 40,
        maxResource: 100,
        lockoutRemaining: 30,
        cast: null,
      },
    }),
  );
  render(
    <>
      <Frames />
      <PlayerCastBar />
    </>,
  );
  const playerResource = screen.getByRole("meter", { name: "player resource" });
  expect(within(playerResource).getByText("65/100")).toBeTruthy();
  expect(playerResource.getAttribute("aria-valuenow")).toBe("65");
  expect(playerResource.getAttribute("aria-valuetext")).toBe("65/100");
  const castBar = screen.getByRole("progressbar", { name: "player casting Rift Bolt" });
  expect(castBar.getAttribute("aria-valuenow")).toBe("67");
  expect(within(castBar).getByText("Rift Bolt")).toBeTruthy();
  expect(within(castBar).getByText("0.5s")).toBeTruthy();
  // By default it is its own movable frame, not part of the player frame.
  expect(castBar.closest(".player-cast-bar")).toBeTruthy();
  expect(castBar.closest(".unit-frame")).toBeNull();
  expect(screen.getAllByRole("progressbar")).toHaveLength(1);
  const targetResource = screen.getByRole("meter", { name: "target resource" });
  expect(within(targetResource).getByText("40/100")).toBeTruthy();
  // The lockout's words run across the health bar, its icon in the socket.
  expect(screen.getAllByText(/^Locked out /).length).toBeGreaterThanOrEqual(1);
});

it("shows errors only after an attempted cast, refreshes repeated errors and expires them", () => {
  vi.useFakeTimers();
  render(<CombatErrors />);
  const area = screen.getByRole("status", { name: "Combat errors" });
  expect(area.textContent).toBe("");
  for (const attackStatus of ["Out of range", "Line of sight blocked", "Other rejection"]) {
    act(() => engine.set(snapshot({ attackStatus })));
    expect(area.textContent).toBe("");
    act(() => dispatch("slot:bar-1-s1"));
    expect(area.textContent).toBe(attackStatus);
    act(() => clearCastFeedback());
  }
  // No enemy to target (the only one is down): nothing to auto-target.
  act(() => engine.set(snapshot({ selected: false, target: { ...snapshot().target, health: 0 } })));
  expect(area.textContent).toBe("");
  act(() => activateSlot("bar-1-s1"));
  expect(area.textContent).toBe("Select a target");
  act(() => vi.advanceTimersByTime(2000));
  act(() => activateSlot("bar-1-s1"));
  act(() => vi.advanceTimersByTime(1000));
  expect(area.textContent).toBe("Select a target");
  act(() => vi.advanceTimersByTime(1500));
  expect(area.textContent).toBe("");
  // Longer than the cast buffer can reach: rejected at once.
  act(() => engine.set(snapshot({ cooldown: 2 })));
  expect(area.textContent).toBe("");
  act(() => activateSlot("bar-1-s1"));
  expect(area.textContent).toContain("Cooldown · ");
  act(() => engine.set(snapshot()));
  act(() => activateSlot("bar-1-s1"));
  expect(area.textContent).toBe("");
  act(() => error.set("Engine unavailable"));
  expect(area.textContent).toBe("");
  expect(screen.queryByRole("region", { name: "Practice round" })).toBeNull();
});

it("says a melee blow faces the wrong way, for an ability and for a waiting swing", () => {
  // The ability's status, before it is sent.
  engine.set(snapshot({ attackStatus: FACING_AWAY }));
  activateSlot("bar-1-s1");
  expect(castError.get()?.message).toBe("You are facing the wrong way");
  // The server's refusal of one that was.
  engine.set(snapshot());
  activateSlot("bar-1-s1");
  observeCastResult(snapshot({ tick: 31, feedback: FACING_AWAY }));
  expect(castError.get()?.message).toBe(FACING_AWAY);
  clearCastFeedback();
  // The weapon: at once, again every 2.5 s, and never while it may swing.
  observeSwingFacing(snapshot(), 0);
  expect(castError.get()).toBeNull();
  observeSwingFacing(snapshot({ facingAway: true }), 1_000);
  expect(castError.get()?.message).toBe(FACING_AWAY);
  clearCastFeedback();
  observeSwingFacing(snapshot({ facingAway: true }), 2_000);
  expect(castError.get()).toBeNull();
  observeSwingFacing(snapshot({ facingAway: true }), 3_500);
  expect(castError.get()?.message).toBe(FACING_AWAY);
  clearCastFeedback();
  observeSwingFacing(snapshot(), 3_600);
  observeSwingFacing(snapshot({ facingAway: true }), 3_700);
  expect(castError.get()?.message).toBe(FACING_AWAY);
});

it("reports authoritative rejections only for submitted casts, not passive feedback", () => {
  observeCastResult(snapshot({ tick: 31, feedback: "Not possible now" }));
  expect(castError.get()).toBeNull();
  activateSlot("bar-1-s1");
  observeCastResult(snapshot({ tick: 30, feedback: "Not possible now" }));
  expect(castError.get()).toBeNull();
  observeCastResult(snapshot({ tick: 31, feedback: "Not possible now" }));
  expect(castError.get()?.message).toBe("Not possible now");
  activateSlot("bar-1-s1");
  observeCastResult(snapshot({ tick: 31, cooldown: 1 }));
  expect(castError.get()).toBeNull();
  activateSlot("bar-1-s1");
  observeCastResult(snapshot({ tick: 31 }));
  expect(castError.get()).toBeNull();
  activateSlot("bar-1-s1");
  observeCastResult(snapshot({ tick: 0 }));
  expect(castError.get()).toBeNull();
});

it("waits while a ground spell is aimed and names its refusals (ADR 0101)", () => {
  const aimed = { spell: "test_ground_blast" as const, placeable: true };
  // Aiming: nothing cast yet, no error, however long it takes.
  beginCast(snapshot({ tick: 30 }), "test_ground_blast");
  observeCastResult(snapshot({ tick: 31, aiming: aimed }));
  observeCastResult(snapshot({ tick: 40, aiming: { ...aimed, placeable: false } }));
  expect(castError.get()).toBeNull();
  // Confirming off the floor: told at once, and still aiming.
  observeCastResult(
    snapshot({ tick: 41, aiming: { ...aimed, placeable: null }, feedback: "Aim at the ground" }),
  );
  expect(castError.get()?.message).toBe("Aim at the ground");
  // Still watched: the server's refusal of the point, once aiming ends.
  observeCastResult(snapshot({ tick: 42, feedback: "Can't target that location" }));
  expect(castError.get()?.message).toBe("Can't target that location");
  clearCastFeedback();
  // Escape ends the aim before anything else, then goes on as usual.
  engine.set(snapshot({ aiming: aimed }));
  const stop = vi.spyOn(input, "requestStopCast");
  dispatch("stopCasting");
  expect(stop).toHaveBeenCalledTimes(1);
});

it("sends a press blocked by the GCD to the cast buffer and watches it until it fires", () => {
  const cast = vi.spyOn(input, "requestCast");
  const onGcd = snapshot({
    cooldown: 0.3,
    player: { ...snapshot().player, gcdRemaining: 9 },
  });
  engine.set(onGcd);
  activateSlot("bar-1-s1");
  expect(cast).toHaveBeenCalledWith("pulse");
  expect(input.castBufferMs).toBe(400);
  expect(castError.get()).toBeNull();
  // Held by the server: no error while it waits, then a fire-time rejection shows.
  observeCastResult({ ...onGcd, tick: 31, player: { ...onGcd.player, buffered: "pulse" } });
  expect(castError.get()).toBeNull();
  observeCastResult(snapshot({ tick: 32, feedback: "Stand still to cast" }));
  expect(castError.get()?.message).toBe("Stand still to cast");
  // A cast in progress also counts, and so does the spell's own cooldown when
  // it ends within reach of the window; a long recharge is rejected at once.
  cast.mockClear();
  engine.set(
    snapshot({
      cooldown: 0.3,
      player: {
        ...snapshot().player,
        cast: { spell: "rift_bolt", remainingTicks: 5, totalTicks: 45 },
      },
    }),
  );
  activateSlot("bar-1-s1");
  expect(cast).toHaveBeenCalledTimes(1);
  engine.set(snapshot({ cooldown: 0.3 }));
  activateSlot("bar-1-s1");
  expect(cast).toHaveBeenCalledTimes(2);
  cast.mockClear();
  engine.set(snapshot({ cooldown: 5 }));
  activateSlot("bar-1-s1");
  expect(cast).not.toHaveBeenCalled();
  expect(castError.get()?.message).toContain("Cooldown · ");
  // With the buffer off, a press during the GCD is rejected locally as before.
  updateConfig((c) => ({ ...c, castBufferMs: 0 }));
  engine.set(onGcd);
  activateSlot("bar-1-s1");
  expect(cast).not.toHaveBeenCalled();
  expect(castError.get()?.message).toContain("Cooldown · ");
});

it("marks the slot whose spell the cast buffer holds", () => {
  engine.set(snapshot({ player: { ...snapshot().player, buffered: "pulse" } }));
  render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      <ActionSlot slot={{ id: "bar-1-s2", ability: "mend" }} number={2} />
    </Tooltip.Provider>,
  );
  expect(screen.getByRole("button", { name: "Slot 1 Pulse" }).getAttribute("data-buffered")).toBe(
    "true",
  );
  expect(
    screen.getByRole("button", { name: "Slot 2 Mend" }).getAttribute("data-buffered"),
  ).toBeNull();
});

it("shares attempted-cast errors for clicks and keys, excluding empty slots and editing", () => {
  engine.set(snapshot({ attackStatus: "Line of sight blocked" }));
  render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      <CombatErrors />
    </Tooltip.Provider>,
  );
  const area = screen.getByRole("status", { name: "Combat errors" });
  // An empty slot (emptied here: the offered abilities may fill every
  // default slot as kits grow).
  updateConfig((c) => ({
    ...c,
    bars: c.bars.map((bar) => ({
      ...bar,
      slots: bar.slots.map((slot) => (slot.id === "bar-1-s12" ? { ...slot, ability: null } : slot)),
    })),
  }));
  act(() => activateSlot("bar-1-s12"));
  expect(area.textContent).toBe("");
  fireEvent.click(screen.getByRole("button", { name: "Slot 1 Pulse" }));
  expect(area.textContent).toBe("Line of sight blocked");
  act(() => {
    clearCastFeedback();
    interaction.set({ ...interaction.get(), layout: true });
    dispatch("slot:bar-1-s1");
  });
  expect(area.textContent).toBe("");
  act(() => {
    interaction.set({ ...interaction.get(), layout: false });
    dispatch("slot:bar-1-s1");
  });
  expect(area.textContent).toBe("Line of sight blocked");
  act(() => dispatch("reset"));
  expect(area.textContent).toBe("");
});

it("activates all four default action-bar spells and allows Mend without an enemy target", () => {
  // A cast code is the spell's index + 1 (ADR 0093).
  const code = (id: string) => (SPELLS.find((spell) => spell.id === id)?.index ?? -2) + 1;
  engine.set(snapshot());
  activateSlot("bar-1-s1");
  expect(input.readInput()[19]).toBe(code("pulse"));
  activateSlot("bar-1-s2");
  expect(input.readInput()[19]).toBe(code("rift_bolt"));
  activateSlot("bar-1-s3");
  expect(input.readInput()[19]).toBe(code("quell"));
  engine.set(snapshot({ selected: false }));
  activateSlot("bar-1-s4");
  expect(input.readInput()[19]).toBe(code("mend"));
});

it("moves the player's cast bar into the player frame when attached, leaving other bars alone", () => {
  const casting = { spell: "mend", remainingTicks: 30, totalTicks: 45 } as const;
  engine.set(
    snapshot({
      player: { ...snapshot().player, cast: casting },
      target: { ...snapshot().target, cast: { ...casting, spell: "rift_bolt" } },
    }),
  );
  render(
    <>
      <Frames />
      <PlayerCastBar />
    </>,
  );
  const own = screen.getByRole("progressbar", { name: "player casting Mend" });
  expect(own.closest(".player-cast-bar")).toBeTruthy();
  const target = screen.getByRole("progressbar", { name: "target casting Rift Bolt" });
  expect(target.closest(".unit-frame.target")).toBeTruthy();

  act(() => updateConfig((c) => ({ ...c, castBarAttached: true })));
  const attached = screen.getByRole("progressbar", { name: "player casting Mend" });
  expect(attached.closest(".unit-frame.player")).toBeTruthy();
  expect(document.querySelector(".player-cast-bar")).toBeNull();
  expect(screen.getByRole("progressbar", { name: "target casting Rift Bolt" })).toBeTruthy();

  // Idle: nothing is shown in either place.
  act(() => {
    updateConfig((c) => ({ ...c, castBarAttached: false }));
    engine.set(snapshot());
  });
  expect(screen.queryAllByRole("progressbar")).toHaveLength(0);
});

it("shows a movable, scalable sample cast bar in the layout editor", () => {
  engine.set(snapshot());
  interaction.set({ panel: null, capture: null, quick: false, layout: true, hovered: null });
  render(<PlayerCastBar />);
  const placed = screen.getByRole("button", { name: "Edit castBar" });
  expect(placed.querySelector(".player-cast-bar .cast-track")).toBeTruthy();
  expect(defaultConfig().frames.castBar).toMatchObject({ x: 0.5, y: 1, visible: true });
  expect(defaultConfig().castBarAttached).toBe(false);
  act(() => interaction.set({ ...interaction.get(), layout: false }));
  expect(screen.queryByRole("button", { name: "Edit castBar" })).toBeNull();
});

it("keeps older saved profiles valid with the new frame and setting defaults", () => {
  const legacy = structuredClone(defaultConfig()) as Partial<ReturnType<typeof defaultConfig>>;
  delete (legacy.frames as Record<string, unknown>).castBar;
  delete legacy.castBarAttached;
  const restored = validateConfig(legacy);
  expect(restored.frames.castBar).toEqual(defaultConfig().frames.castBar);
  // A profile laid out before ADR 0202 gets it where it was then.
  const { castBar: _, ...frames } = defaultConfig().frames;
  const earlier = Object.fromEntries(
    Object.entries(frames).map(([id, { px: _px, ...place }]) => [id, place]),
  );
  expect(validateConfig({ frames: earlier }).frames.castBar).toEqual(layout(0.5, 0.78));
  expect(restored.castBarAttached).toBe(false);
  expect(validateConfig({ ...defaultConfig(), castBarAttached: "yes" }).castBarAttached).toBe(
    false,
  );
});

it("keeps the live player cast bar pointer-transparent but draggable while editing", () => {
  // The pointer-events rule itself is checked in tests/unit/hud-css.test.mjs.
  engine.set(
    snapshot({
      player: { ...snapshot().player, cast: { spell: "mend", remainingTicks: 30, totalTicks: 45 } },
    }),
  );
  render(<PlayerCastBar />);
  expect(document.querySelector(".player-cast-bar-live")).toBeTruthy();
  act(() => interaction.set({ ...interaction.get(), layout: true }));
  expect(document.querySelector(".player-cast-bar")).toBeTruthy();
  expect(document.querySelector(".player-cast-bar-live")).toBeNull();
});

it("previews the attached bar in the player frame and drops a stale castBar selection", () => {
  engine.set(snapshot());
  interaction.set({ panel: null, capture: null, quick: false, layout: true, hovered: null });
  selectedLayout.set("castBar");
  render(
    <>
      <Frames />
      <PlayerCastBar />
      <LayoutSettings />
    </>,
  );
  expect(screen.getByText("Selected: Cast bar")).toBeTruthy();
  openTab("General");
  fireEvent.click(screen.getByLabelText("Attach player cast bar to the player frame"));
  expect(selectedLayout.get()).toBeNull();
  expect(document.querySelector(".player-cast-bar")).toBeNull();
  const preview = screen.getByRole("progressbar", { name: "player casting Rift Bolt" });
  expect(preview.closest(".unit-frame.player")).toBeTruthy();
});

it("places the player cast bar at its final position in the very first paint", () => {
  // Regression (playtest 2026-11-22): the bar flashed higher up for a frame
  // because it was measured after paint from a 260×110 placeholder size.
  const width = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(280);
  const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(24);
  engine.set(
    snapshot({
      player: { ...snapshot().player, cast: { spell: "mend", remainingTicks: 30, totalTicks: 45 } },
    }),
  );
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  // flushSync commits and runs layout effects synchronously; passive effects
  // (where the old measurement lived) have not run yet, as at first paint.
  flushSync(() => root.render(<PlayerCastBar />));
  const placed = host.querySelector<HTMLElement>(".placed")!;
  const expected = innerHeight - 24 - 24 - 192 + 12;
  expect(parseFloat(placed.style.top)).toBeCloseTo(expected, 1);
  expect(parseFloat(placed.style.left)).toBeCloseTo(0.5 * (innerWidth - 24 - 280) + 12, 1);
  act(() => root.unmount());
  host.remove();
  width.mockRestore();
  height.mockRestore();
});
