import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { initial } from "../../web/src/domain/preferences/schema";
import { LayoutSettings } from "../../web/src/features/layout-editor/LayoutSettings";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { config, persistence, preferences, updateConfig } from "../../web/src/state/config";
import { selectedPart, setPart } from "../../web/src/state/frame-parts";
import { engine, focus, interaction, selectedLayout } from "../../web/src/state/session";
import { teamSnapshot } from "./fixtures";
import { openTab } from "./tabs";

beforeEach(() => {
  preferences.set(initial());
  focus.set(null);
  selectedLayout.set(null);
  selectedPart.set(null);
  engine.set(adaptSnapshot({ ...teamSnapshot(2), maxHealth: 100 }));
  interaction.set({ panel: null, quick: false, layout: true, hovered: null, capture: null });
  updateConfig((c) => ({ ...c, layoutGrid: { ...c.layoutGrid, snap: false } }));
});
afterEach(() => {
  cleanup();
  interaction.set({ ...interaction.get(), layout: false });
  clearTimeout(persistence.timer);
});

const editor = () =>
  render(
    <>
      <LayoutSettings />
      <Frames />
    </>,
  );
const frame = (id: string) => screen.getByRole("button", { name: `Edit ${id}` });
const parts = (id: string, part: string) => [
  ...frame(id).querySelectorAll<HTMLElement>(`.part-${part}`),
];
const saved = (id: "player" | "target" | "opponents" | "team") => config().frames[id];
function drag(el: HTMLElement, dx: number, dy: number) {
  fireEvent.pointerDown(el, { button: 0, clientX: 300, clientY: 300, pointerId: 1 });
  fireEvent.pointerMove(el, { clientX: 300 + dx, clientY: 300 + dy, pointerId: 1 });
}
const drop = (el: HTMLElement) => fireEvent.pointerUp(el, { pointerId: 1 });

it("drags a part of the selected frame, on every frame of a list, and not the frame", () => {
  editor();
  const before = saved("opponents");
  // Until its frame is selected a part is only a piece of the frame.
  expect(parts("opponents", "castBar")[0].dataset.part).toBeUndefined();
  act(() => selectedLayout.set("opponents"));
  const [bar] = parts("opponents", "castBar");
  drag(bar, 24, -10);
  // The preview moves on all three before anything is saved.
  for (const each of parts("opponents", "castBar"))
    expect(each.style.transform).toBe("translate(24px, -10px) scale(1)");
  expect(saved("opponents")).toBe(before);
  drop(bar);
  expect(saved("opponents")).toEqual({
    ...before,
    parts: { castBar: { x: 24, y: -10, scale: 1, visible: true } },
  });
  expect(selectedPart.get()).toEqual({ frame: "opponents", part: "castBar" });
  // The frame itself takes the selection back, and moves as before.
  drag(frame("opponents"), -50, 0);
  drop(frame("opponents"));
  expect(selectedPart.get()).toBeNull();
  expect(saved("opponents").x).toBeLessThan(before.x);
  expect(saved("opponents").parts?.castBar?.x).toBe(24);
});

it("moves the selected part with the arrow keys, from the frame and from the list", () => {
  editor();
  act(() => selectedLayout.set("target"));
  openTab("Parts");
  const button = within(screen.getByRole("group", { name: "Parts" })).getByRole("button", {
    name: "Debuffs",
  });
  fireEvent.click(button);
  expect(button.getAttribute("aria-pressed")).toBe("true");
  const at = saved("target").x;
  fireEvent.keyDown(button, { code: "ArrowRight" });
  fireEvent.keyDown(frame("target"), { code: "ArrowDown" });
  expect(saved("target").parts?.debuffs).toMatchObject({ x: 1, y: 1 });
  expect(saved("target").x).toBe(at);
});

it("sizes, turns off, turns around and resets a part", () => {
  editor();
  act(() => selectedLayout.set("target"));
  act(() => selectedPart.set({ frame: "target", part: "buffs" }));
  fireEvent.change(screen.getByLabelText("Part size"), { target: { value: "1.5" } });
  fireEvent.click(screen.getByRole("checkbox", { name: "Icons grow to the left" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "Show buffs" }));
  expect(saved("target").parts?.buffs).toEqual({
    x: 0,
    y: 0,
    scale: 1.5,
    visible: false,
    grow: "left",
  });
  // Off, it can still be found while its frame is selected.
  expect(parts("target", "buffs")[0].className).toContain("part-off");
  expect(parts("target", "buffs")[0].querySelector(".aura-row")?.getAttribute("data-align")).toBe(
    "end",
  );
  act(() => selectedLayout.set("player"));
  expect(parts("target", "buffs")).toHaveLength(0);
  act(() => selectedLayout.set("target"));
  fireEvent.click(screen.getByRole("button", { name: "Reset part" }));
  expect(saved("target")).not.toHaveProperty("parts");
});

it("sets the gap of a list, and resets it and the parts with the frame", () => {
  editor();
  act(() => selectedLayout.set("player"));
  expect(screen.queryByLabelText("Gap between frames")).toBeNull();
  act(() => selectedLayout.set("opponents"));
  fireEvent.change(screen.getByLabelText("Gap between frames"), { target: { value: "70" } });
  expect(saved("opponents").gap).toBe(70);
  expect(
    screen.getByRole("group", { name: "Opponents" }).style.getPropertyValue("--list-gap"),
  ).toBe("70px");
  expect(saved("team").gap).toBeUndefined();
  act(() => setPart("opponents", "dr", { x: 5, y: 5, scale: 1, visible: true }));
  const fresh = initial().profiles[0].config.frames.opponents;
  fireEvent.click(screen.getByRole("button", { name: "Reset selected" }));
  expect(saved("opponents")).toEqual(fresh);
});

it("leaves the parts of a locked frame where they are", () => {
  updateConfig((c) => ({
    ...c,
    frames: { ...c.frames, target: { ...c.frames.target, locked: true } },
  }));
  editor();
  act(() => selectedLayout.set("target"));
  const [mark] = parts("target", "combat");
  drag(mark, 30, 30);
  drop(mark);
  fireEvent.keyDown(frame("target"), { code: "ArrowDown" });
  expect(saved("target")).not.toHaveProperty("parts");
});

it("draws a match with the saved parts, a part turned off left out", () => {
  updateConfig((c) => ({
    ...c,
    frames: {
      ...c.frames,
      opponents: {
        ...c.frames.opponents,
        parts: {
          combat: { x: -90, y: 4, scale: 1.5, visible: true },
          castBar: { x: 0, y: 0, scale: 1, visible: false },
        },
      },
    },
  }));
  interaction.set({ ...interaction.get(), layout: false });
  const base = { ...teamSnapshot(2), maxHealth: 100 };
  engine.set(
    adaptSnapshot({
      ...base,
      roster: base.roster?.map((unit) => ({
        ...unit,
        inCombat: true,
        cast: { spell: "rift_bolt", remainingTicks: 20, totalTicks: 45 },
      })),
    }),
  );
  render(<Frames />);
  const enemy = screen.getAllByRole("region", { name: "opponent status" })[0];
  expect(enemy.querySelector<HTMLElement>(".part-combat")?.style.transform).toBe(
    "translate(-90px, 4px) scale(1.5)",
  );
  expect(enemy.querySelector("[data-part]")).toBeNull();
  expect(within(enemy).queryByRole("progressbar")).toBeNull();
  const mate = screen.getByRole("region", { name: "teammate status" });
  expect(within(mate).getByRole("progressbar")).toBeTruthy();
});

it("opens the tab of what is clicked on the screen", () => {
  editor();
  const open = () =>
    screen.getByRole("tab", { selected: true }).querySelector(".kit-tab-label")?.textContent;
  const click = (el: HTMLElement) => {
    fireEvent.pointerDown(el, { button: 0, clientX: 300, clientY: 300, pointerId: 1 });
    fireEvent.pointerUp(el, { pointerId: 1 });
    fireEvent.click(el);
  };
  expect(open()).toBe("Selected");
  expect(screen.getByText("Click a frame on the screen to change it.")).toBeTruthy();
  openTab("General");
  click(frame("opponents"));
  expect(open()).toBe("Selected");
  // Already selected, and clicked again from another tab.
  openTab("General");
  click(frame("opponents"));
  expect(open()).toBe("Selected");
  // A part opens Parts, which stays for the next unit frame and no other.
  click(parts("opponents", "castBar")[0]);
  expect(open()).toBe("Parts");
  click(frame("target"));
  expect(open()).toBe("Parts");
  expect(screen.getByRole("heading", { name: "Target frame" })).toBeTruthy();
  act(() => selectedLayout.set("chat"));
  expect(open()).toBe("Selected");
  // Picking a bar while on its tab chooses the one to remove.
  openTab("Action bars");
  act(() => selectedLayout.set(config().bars[0].id));
  expect(open()).toBe("Action bars");
  expect(screen.getByRole("button", { name: "Remove bar 1" })).toBeTruthy();
});
