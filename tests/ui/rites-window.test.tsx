import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { guideBlocks, RitesWindow } from "../../web/src/features/rites/RitesWindow";
import { RITE_GUIDE } from "../../web/src/domain/rites/language";
import { config, preferences, updateConfig } from "../../web/src/state/config";
import { createRite, placeRite } from "../../web/src/state/rites";
import { engine, interaction } from "../../web/src/state/session";
import { closeLauncherWindows, ritesWindowVisible } from "../../web/src/state/windows";
import { Launcher } from "../../web/src/features/launcher/Launcher";
import { WindowDock } from "../../web/src/features/launcher/WindowDock";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { snapshot } from "./fixtures";

beforeEach(() => {
  preferences.set(initial());
  engine.set(snapshot());
  interaction.set({ panel: null, capture: null, quick: false, layout: false, hovered: null });
  ritesWindowVisible.set(true);
});

afterEach(() => {
  cleanup();
  preferences.set(initial());
});

const view = () =>
  render(
    <TooltipProvider>
      <RitesWindow />
    </TooltipProvider>,
  );

it("lists the saved rites with their names and a subtitle", () => {
  createRite("Opener", "cast Pulse");
  createRite("Heals", "cast Mend at me");
  view();
  expect(screen.getByRole("dialog", { name: "Rites" })).toBeTruthy();
  expect(screen.getByText("Write your own casting orders.")).toBeTruthy();
  const list = screen.getByRole("list", { name: "Your rites" });
  expect(within(list).getByRole("button", { name: "Opener" })).toBeTruthy();
  expect(within(list).getByRole("button", { name: "Heals" })).toBeTruthy();
  // The first is chosen and shown in the editor.
  expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe("Opener");
  expect(screen.getByLabelText<HTMLTextAreaElement>("Orders").value).toBe("cast Pulse");
});

it("creates a rite and edits its name and text", () => {
  view();
  expect(screen.getByText(/No rites yet/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "New rite" }));
  expect(config().rites).toHaveLength(1);
  const name = screen.getByLabelText<HTMLInputElement>("Name");
  fireEvent.change(name, { target: { value: "My opener" } });
  expect(name.value).toBe("My opener");
  expect(config().rites[0].name).toBe("My opener");
  fireEvent.change(screen.getByLabelText("Orders"), { target: { value: "cast Pulse" } });
  expect(config().rites[0].text).toBe("cast Pulse");
  expect(screen.getByText("The next press casts Pulse.")).toBeTruthy();
});

it("shows each problem under the editor with its line number", () => {
  createRite("Broken", "cast Pulse\n\nfrobnicate the target");
  view();
  const problems = screen.getByRole("list", { name: "Problems" });
  expect(within(problems).getByText(/^Line 3: /)).toBeTruthy();
  expect(screen.getByLabelText("Orders").getAttribute("aria-invalid")).toBe("true");
  expect(screen.getByRole("button", { name: "Broken (1 problem)" })).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Orders"), { target: { value: "cast Pulse" } });
  expect(screen.queryByRole("list", { name: "Problems" })).toBeNull();
});

it("deletes a rite only after confirming, and empties its slots", () => {
  const id = createRite("Gone", "cast Pulse")!;
  const slot = config().bars[0].slots[5].id;
  placeRite(slot, id);
  view();
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  expect(config().rites).toHaveLength(1);
  const confirm = screen.getByRole("group", { name: "Confirm delete" });
  fireEvent.click(within(confirm).getByRole("button", { name: "Keep" }));
  expect(config().rites).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  fireEvent.click(
    within(screen.getByRole("group", { name: "Confirm delete" })).getByRole("button", {
      name: "Delete",
    }),
  );
  expect(config().rites).toHaveLength(0);
  expect(config().bars[0].slots[5].rite).toBeUndefined();
  expect(screen.getByText(/No rites yet/)).toBeTruthy();
});

it("puts a rite in the first empty slot", () => {
  const id = createRite("Placed", "cast Pulse")!;
  updateConfig((c) => ({
    ...c,
    bars: c.bars.map((bar, i) =>
      i === 0
        ? { ...bar, slots: bar.slots.map((s, j) => (j === 2 ? { ...s, ability: null } : s)) }
        : bar,
    ),
  }));
  const empty = config()
    .bars.flatMap((bar) => bar.slots)
    .find((s) => s.ability === null && !s.rite)!;
  view();
  fireEvent.click(screen.getByRole("button", { name: "Put on bar" }));
  const placed = config()
    .bars.flatMap((bar) => bar.slots)
    .find((s) => s.id === empty.id)!;
  expect(placed.rite).toBe(id);
  expect(screen.getByRole("status").textContent).toMatch(/Placed/);
});

it("shows the guide in a section that opens", () => {
  createRite("Any", "");
  const { container } = view();
  const details = container.querySelector("details.rite-guide")!;
  expect(within(details as HTMLElement).getByText("How rites work")).toBeTruthy();
  expect(details.querySelector("pre code")?.textContent).toContain("cast <spell>");
  expect(details.querySelector("h3")).toBeTruthy();
});

it("reads the guide into headings, paragraphs and code", () => {
  const blocks = guideBlocks(RITE_GUIDE);
  expect(blocks.some((b) => b.kind === "heading" && b.lines[0] === "EXAMPLES")).toBe(true);
  const examples = blocks.find((b) => b.kind === "code" && b.lines.some((l) => l.startsWith("#")));
  // A blank line between examples stays inside the one code block.
  expect(examples?.lines).toContain("");
});

it("shows a rite's spell icon and mark on an action slot", () => {
  const id = createRite("Opener", "cast Pulse")!;
  const { container } = render(
    <TooltipProvider>
      <ActionSlot slot={{ id: "bar-1-s9", ability: null, rite: id }} number={9} />
    </TooltipProvider>,
  );
  const button = container.querySelector<HTMLElement>(".action-slot")!;
  expect(button.dataset.rite).toBe("true");
  expect(button.getAttribute("aria-label")).toBe("Slot 9 rite Opener: Pulse");
  expect(button.className).not.toContain("empty");
  expect(container.querySelector(".spell-icon, .spell-symbol")).toBeTruthy();
  expect(container.querySelector(".rite-mark")).toBeTruthy();
  expect(container.querySelector(".rite-mark-warning")).toBeNull();
});

it("marks a rite with problems on its slot", () => {
  const id = createRite("Broken", "cast Pulse\nnonsense")!;
  const { container } = render(
    <TooltipProvider>
      <ActionSlot slot={{ id: "bar-1-s9", ability: null, rite: id }} number={9} />
    </TooltipProvider>,
  );
  expect(container.querySelector(".rite-mark-warning")).toBeTruthy();
  expect(container.querySelector(".action-slot")?.getAttribute("aria-label")).toContain(
    "(has problems)",
  );
  act(() => {
    updateConfig((c) => ({ ...c, rites: c.rites.map((r) => ({ ...r, text: "cast Pulse" })) }));
  });
  expect(container.querySelector(".rite-mark-warning")).toBeNull();
});

it("opens from the launcher's R into the window dock and closes with Escape's sweep", () => {
  ritesWindowVisible.set(false);
  render(
    <TooltipProvider>
      <Launcher />
      <WindowDock />
    </TooltipProvider>,
  );
  expect(screen.queryByRole("dialog", { name: "Rites" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Rites" }));
  expect(screen.getByRole("dialog", { name: "Rites" })).toBeTruthy();
  act(() => {
    expect(closeLauncherWindows()).toBe(true);
  });
  expect(screen.queryByRole("dialog", { name: "Rites" })).toBeNull();
});
