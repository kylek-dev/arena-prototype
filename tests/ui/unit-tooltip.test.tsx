import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { UnitTooltip } from "../../web/src/features/unit-frames/UnitTooltip";
import { UnitFrame } from "../../web/src/features/unit-frames/UnitFrame";
import { unitClassName } from "../../web/src/domain/classes";
import { classEmblem } from "../../web/src/domain/class-icons";
import type { Aura } from "../../web/src/domain/units/auras";
import { LayoutSettings } from "../../web/src/features/layout-editor/LayoutSettings";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";
import { hoveredFrame, installUnitHover } from "../../web/src/runtime/unit-hover";
import { input } from "../../web/src/runtime/commands";
import { updateConfig, config } from "../../web/src/state/config";
import { draggingSpell, engine, error, focus, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

beforeEach(() => {
  input.cancel();
  hoveredFrame.set(null);
  engine.set(snapshot());
  focus.set(null);
  error.set("");
  draggingSpell.set(false);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  updateConfig(() => defaultConfig());
});
afterEach(cleanup);

it("shows one shared tooltip for all frame tags without selecting or focusing", () => {
  focus.set(snapshot().target.id);
  render(
    <>
      <Frames />
      <UnitTooltip />
    </>,
  );
  for (const role of ["player", "target", "focus", "opponent"]) {
    const frame = screen.getByRole("region", { name: `${role} status` }).closest("button")!;
    fireEvent.mouseEnter(frame);
    const tooltip = screen.getByRole("tooltip");
    expect(within(tooltip).getByText(role === "player" ? "Player" : "Enemy Bot")).toBeTruthy();
    expect(within(tooltip).getByText("Health")).toBeTruthy();
    fireEvent.mouseLeave(frame);
    expect(screen.queryByRole("tooltip")).toBeNull();
  }
  expect(input.select).toBe(false);
  expect(input.selectPlayer).toBe(false);
  expect(focus.get()).toBe(snapshot().target.id);
});

it("uses live world identity/health, clears misses, and supports older snapshots", () => {
  render(<UnitTooltip />);
  expect(screen.queryByRole("tooltip")).toBeNull();
  act(() => engine.set(snapshot({ hoveredUnit: "Player" })));
  expect(within(screen.getByRole("tooltip")).getByText("Player")).toBeTruthy();
  act(() =>
    engine.set(snapshot({ hoveredUnit: "Opponent1", target: { ...snapshot().target, health: 0 } })),
  );
  expect(screen.getByText("0/100")).toBeTruthy();
  expect(screen.getByText("Defeated")).toBeTruthy();
  act(() => engine.set(snapshot({ hoveredUnit: null })));
  expect(screen.queryByRole("tooltip")).toBeNull();
});

it("lists health at scale and every resource with exact amounts (ADR 0094)", () => {
  render(<UnitTooltip />);
  act(() =>
    engine.set(
      snapshot({
        hoveredUnit: "Opponent1",
        target: {
          ...snapshot().target,
          health: 22_500,
          maxHealth: 30_000,
          resource: 40,
          maxResource: 100,
          resources: [
            { id: "Mana", value: 40, max: 100 },
            { id: "Toxicity", value: 75, max: 100 },
          ],
        },
      }),
    ),
  );
  const tooltip = screen.getByRole("tooltip");
  expect(within(tooltip).getByText("22,500/30,000")).toBeTruthy();
  expect(within(tooltip).getByText("Mana")).toBeTruthy();
  expect(within(tooltip).getByText("40/100")).toBeTruthy();
  expect(within(tooltip).getByText("Toxicity")).toBeTruthy();
  expect(within(tooltip).getByText("75/100")).toBeTruthy();
});

it("suppresses during exclusive modes and drags but previews/selects in layout mode", () => {
  hoveredFrame.set("Player");
  render(
    <>
      <UnitTooltip />
      <LayoutSettings />
    </>,
  );
  expect(screen.getByRole("tooltip")).toBeTruthy();
  act(() => draggingSpell.set(true));
  expect(screen.queryByRole("tooltip")).toBeNull();
  act(() => draggingSpell.set(false));
  for (const change of [
    { quick: true },
    { panel: "menu" as const },
    { panel: "settings" as const },
    { capture: { action: "menu", entry: 0 as const } },
  ]) {
    act(() =>
      interaction.set({
        panel: null,
        quick: false,
        layout: false,
        hovered: null,
        capture: null,
        ...change,
      }),
    );
    expect(screen.queryByRole("tooltip")).toBeNull();
  }
  act(() =>
    interaction.set({ panel: null, quick: false, layout: true, hovered: null, capture: null }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Edit unitTooltip" }));
  expect(screen.getByText("Selected: Unit tooltip")).toBeTruthy();
  fireEvent.click(screen.getByLabelText("Visible"));
  expect(config().frames.unitTooltip.visible).toBe(false);
  expect(screen.getByText("Unit tooltip · layout preview")).toBeTruthy();
  act(() => interaction.set({ ...interaction.get(), layout: false }));
  expect(screen.queryByRole("tooltip")).toBeNull();
});

it("adds bottom-right placement to old profiles and round trips custom layout", () => {
  const old = {
    ...defaultConfig(),
    frames: { player: { ...defaultConfig().frames.player, x: 0.4 } },
  };
  const migrated = validateConfig(old);
  expect(migrated.frames.player.x).toBe(0.4);
  // Bottom right, above the launcher's row in the corner.
  expect(migrated.frames.unitTooltip).toEqual({
    x: 1,
    y: 0.86,
    scale: 1,
    visible: true,
    locked: false,
  });
  migrated.frames.unitTooltip = { x: 0.3, y: 0.6, scale: 1.2, visible: false, locked: true };
  expect(validateConfig(JSON.parse(JSON.stringify(migrated))).frames.unitTooltip).toEqual(
    migrated.frames.unitTooltip,
  );
});

it("only publishes unpressed canvas coordinates and clears on exit, blur, escape and disposal", () => {
  const canvas = document.createElement("canvas");
  document.body.append(canvas);
  const hover = installUnitHover(canvas);
  const move = () => fireEvent.mouseMove(canvas, { clientX: 20, clientY: 30 });
  move();
  expect(hover.read()).toEqual([20, 30]);
  fireEvent.mouseMove(document.body);
  expect(hover.read()).toEqual([]);
  move();
  fireEvent.mouseLeave(canvas);
  expect(hover.read()).toEqual([]);
  move();
  fireEvent.mouseDown(canvas);
  expect(hover.read()).toEqual([]);
  fireEvent.mouseMove(canvas, { buttons: 1 });
  expect(hover.read()).toEqual([]);
  // A middle or side button (a binding's, which may aim a ground spell at
  // the cursor) keeps it.
  move();
  fireEvent.mouseDown(canvas, { button: 1 });
  fireEvent.mouseMove(canvas, { clientX: 25, clientY: 35, buttons: 4 });
  expect(hover.read()).toEqual([25, 35]);
  fireEvent.mouseDown(canvas, { button: 3 });
  expect(hover.read()).toEqual([25, 35]);
  move();
  fireEvent.blur(window);
  expect(hover.read()).toEqual([]);
  move();
  fireEvent.keyDown(document, { key: "Escape" });
  expect(hover.read()).toEqual([]);
  hover.dispose();
  move();
  expect(hover.read()).toEqual([]);
  canvas.remove();
});

it("names each unit's class in its tooltip, never in the frame", () => {
  expect(unitClassName("nightblade")).toBe("Nightblade");
  expect(unitClassName("test")).toBe("Test kit");
  expect(unitClassName(undefined)).toBeNull();
  expect(unitClassName("no_such_class")).toBeNull();
  const unit = (classId?: string) => ({
    id: "practice-actor-2",
    name: "Kestrel#4821",
    health: 30_000,
    maxHealth: 30_000,
    ...(classId ? { classId } : {}),
  });
  const roles = ["player", "target", "focus", "teammate", "opponent"] as const;
  for (const role of roles) {
    const { container, unmount } = render(<UnitFrame role={role} unit={unit("gladiator")} />);
    const name = container.querySelector(".unit-heading .unit-name")!;
    expect(name.querySelector("strong")?.textContent).toBe("Kestrel#4821");
    // The class shows in the tooltip only, never in the frame (the user,
    // 2026-12-21).
    expect(container.querySelector(".unit-class")).toBeNull();
    unmount();
  }
  // No class named (an older engine, a layout sample): no empty suffix.
  const { container } = render(<UnitFrame role="target" unit={unit()} />);
  expect(container.querySelector(".unit-class")).toBeNull();
  cleanup();
  render(<UnitTooltip />);
  act(() =>
    engine.set(
      snapshot({
        hoveredUnit: "Opponent1",
        target: { ...snapshot().target, classId: "plaguedoctor" },
      }),
    ),
  );
  const tooltip = screen.getByRole("tooltip");
  expect(within(tooltip).getByText("Class")).toBeTruthy();
  expect(within(tooltip).getByText("PlagueDoctor")).toBeTruthy();
});

const STUN: Aura = {
  spell: "clout",
  kind: "control",
  control: "stun",
  debuff: true,
  remainingTicks: 41,
  durationTicks: 60,
  caster: "Player",
};

it("shows the class emblem in the portrait until a status takes the socket", () => {
  const emblem = classEmblem({ emblem: "nightblade-emblem" });
  const unit = (auras: Aura[] = []) => ({
    id: "practice-actor-2",
    name: "Kestrel#4821",
    health: 30_000,
    maxHealth: 30_000,
    classId: "nightblade",
    auras,
  });
  const { container, rerender } = render(<UnitFrame role="target" unit={unit()} />);
  const socket = () => container.querySelector(".unit-socket")!;
  expect(socket().querySelector(".class-emblem img")?.getAttribute("src") ?? null).toBe(
    emblem?.x1 ?? null,
  );
  // A stun takes the socket: its icon, not the emblem.
  rerender(<UnitFrame role="target" unit={unit([STUN])} />);
  expect(socket().querySelector("[data-control]")?.getAttribute("data-control")).toBe("stun");
  expect(socket().querySelector(".class-emblem")).toBeNull();
  // A frame without a socket never shows it beside the name.
  rerender(<UnitFrame role="target" portrait={false} unit={unit()} />);
  expect(container.querySelector(".class-emblem")).toBeNull();
});
