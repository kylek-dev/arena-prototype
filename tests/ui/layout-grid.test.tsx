import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { LayoutGrid } from "../../web/src/features/layout-editor/LayoutGrid";
import { LayoutSettings } from "../../web/src/features/layout-editor/LayoutSettings";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { config, persistence, preferences } from "../../web/src/state/config";
import { engine, interaction, selectedLayout } from "../../web/src/state/session";
import { snapshot } from "./fixtures";
import { openTab } from "./tabs";

beforeEach(() => {
  preferences.set(initial());
  engine.set(snapshot({ selected: false }));
  selectedLayout.set(null);
  interaction.set({ panel: null, quick: false, layout: true, hovered: null, capture: null });
});
afterEach(() => {
  cleanup();
  interaction.set({ ...interaction.get(), layout: false });
  clearTimeout(persistence.timer);
});

const left = (el: HTMLElement) => parseFloat(el.style.left);
const top = (el: HTMLElement) => parseFloat(el.style.top);
function drag(el: HTMLElement, dx: number, dy: number) {
  fireEvent.pointerDown(el, { button: 0, clientX: 300, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(el, { clientX: 300 + dx, clientY: 300 + dy, pointerId: 1 });
  fireEvent.pointerUp(el, { pointerId: 1 });
}

it("draws the grid while editing and follows its settings", () => {
  render(
    <>
      <LayoutGrid />
      <LayoutSettings />
    </>,
  );
  const grid = document.querySelector<HTMLElement>(".layout-grid")!;
  expect(grid.style.getPropertyValue("--grid")).toBe("32px");
  expect(grid.classList.contains("snapping")).toBe(true);
  openTab("General");
  fireEvent.change(screen.getByLabelText("Grid size"), { target: { value: "48" } });
  expect(
    document.querySelector<HTMLElement>(".layout-grid")!.style.getPropertyValue("--grid"),
  ).toBe("48px");
  fireEvent.click(screen.getByRole("checkbox", { name: "Show grid while editing" }));
  expect(document.querySelector(".layout-grid")).toBeNull();
  expect(config().layoutGrid.show).toBe(false);
});

it("snaps a dragged or arrowed frame's corner to the grid, and leaves it free when off", () => {
  render(
    <>
      <Frames />
      <LayoutSettings />
    </>,
  );
  const frame = screen.getByRole("button", { name: "Edit target" });
  drag(frame, -137, 53);
  // On the grid: lines every 32 px from 12 px in.
  expect((left(frame) - 12) % 32).toBe(0);
  expect((top(frame) - 12) % 32).toBe(0);
  const before = left(frame);
  fireEvent.keyDown(frame, { code: "ArrowRight" });
  expect(left(frame)).toBe(before + 32);
  openTab("General");
  fireEvent.click(screen.getByRole("checkbox", { name: "Snap to grid" }));
  expect(config().layoutGrid.snap).toBe(false);
  drag(frame, 37, 0);
  expect((left(frame) - 12) % 32).not.toBe(0);
  fireEvent.keyDown(frame, { code: "ArrowLeft" });
  expect((left(frame) - 12) % 32).not.toBe(0);
});
