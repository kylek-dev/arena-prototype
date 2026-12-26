import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { Modal } from "../../web/src/ui/Dialog";
import { SearchField } from "../../web/src/ui/SearchField";
import { UnitFrame } from "../../web/src/features/unit-frames/UnitFrame";
import { ActionSlot } from "../../web/src/features/action-bars/ActionSlot";
import { ActionBars } from "../../web/src/features/action-bars/ActionBars";
import { Spellbook } from "../../web/src/features/spellbook/Spellbook";
import { BindingsEditor, BindingConflict } from "../../web/src/features/keybindings/BindingsEditor";
import { ProfileSettings } from "../../web/src/features/settings/ProfileSettings";
import { BarSettings } from "../../web/src/features/settings/BarSettings";
import { Loading } from "../../web/src/features/loading/Loading";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { LayoutSettings, LayoutToolbar } from "../../web/src/features/layout-editor/LayoutSettings";
import { initial, defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";
import { input, interactEntity } from "../../web/src/runtime/commands";
import { engine, error, focus, interaction, selectedLayout } from "../../web/src/state/session";
import { preferences, persistence, saveMessage, updateConfig } from "../../web/src/state/config";
import { acceptBinding, pendingBinding } from "../../web/src/state/binding-capture";
import { chord } from "../../web/src/domain/bindings/model";
import { snapshot } from "./fixtures";
import { moveSpell, dropSpell, hitTarget } from "./drag-fixture";
import { endDrag, installSpellDragging } from "../../web/src/runtime/spell-drag";
import { preferenceSyncStatus } from "../../web/src/state/preference-sync";

beforeEach(() => {
  preferences.set(initial());
  engine.set(snapshot());
  focus.set(null);
  error.set("");
  saveMessage.set("");
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  pendingBinding.set(null);
  selectedLayout.set(null);
  input.select = false;
});

afterEach(() => {
  cleanup();
  endDrag();
  clearTimeout(persistence.timer);
});

it("uses one unit frame for empty, dead, selected and focused units", () => {
  const { rerender } = render(<UnitFrame role="target" unit={null} />);
  expect(screen.getByRole("region", { name: "target status" })).toBeTruthy();
  const unit = { id: "e", name: "Enemy Bot", health: 0, maxHealth: 100 };
  rerender(<UnitFrame role="focus" unit={unit} />);
  expect(screen.getByText("Enemy Bot")).toBeTruthy();
  expect(screen.getByText("0/100")).toBeTruthy();
  expect(screen.queryByText("Defeated")).toBeNull();
  expect(screen.getByRole("meter", { name: "focus health" }).getAttribute("aria-valuenow")).toBe(
    "0",
  );
});

it("traps modal focus and returns it to the opener", async () => {
  const user = userEvent.setup();
  const opener = document.createElement("button");
  opener.textContent = "Opener";
  document.body.append(opener);
  opener.focus();
  let closed = false;
  const { unmount } = render(
    <Modal
      title="Example"
      close={() => {
        closed = true;
      }}
    >
      <button>Inside</button>
    </Modal>,
  );
  expect(screen.getByRole("dialog").contains(document.activeElement)).toBe(true);
  await user.tab({ shift: true });
  expect(screen.getByRole("dialog").contains(document.activeElement)).toBe(true);
  await user.keyboard("{Escape}");
  expect(closed).toBe(true);
  unmount();
  await waitFor(() => expect(document.activeElement).toBe(opener));
  opener.remove();
});

it("empties a filled search field on Escape before it closes the window", async () => {
  const user = userEvent.setup();
  let closed = 0;
  function Example() {
    const [value, setValue] = useState("");
    return (
      <Modal title="Example" close={() => closed++}>
        <SearchField label="Search example" value={value} onChange={setValue} />
      </Modal>
    );
  }
  render(<Example />);
  const field = screen.getByRole("searchbox", { name: "Search example" }) as HTMLInputElement;
  await user.type(field, "font");
  await user.keyboard("{Escape}");
  expect([field.value, closed]).toEqual(["", 0]);
  await user.keyboard("{Escape}");
  expect(closed).toBe(1);
});

it("has a draggable spellbook of icons and names with no assignment forms", () => {
  render(
    <Tooltip.Provider>
      <Spellbook />
      <ActionSlot slot={{ id: "bar-1-s5", ability: null }} number={5} />
    </Tooltip.Provider>,
  );
  const spell = screen.getByRole("button", { name: "Pulse spell" });
  expect(screen.getByRole("button", { name: "Rift Bolt spell" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Quell spell" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Mend spell" })).toBeTruthy();
  expect(spell.getAttribute("data-spell-draggable")).toBe("true");
  expect(spell.textContent).toContain("Pulse");
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.queryByRole("button", { name: "Place Pulse" })).toBeNull();
  const canvas = document.createElement("canvas");
  const stop = installSpellDragging(canvas);
  hitTarget(screen.getByRole("button", { name: "Slot 5 empty" }));
  fireEvent.pointerDown(spell, { pointerId: 1, button: 0, clientX: 100, clientY: 100 });
  moveSpell();
  dropSpell();
  stop();
  expect(preferences.get().profiles[0].config.bars[0].slots[4].ability).toBe("pulse");
  expect(preferences.get().profiles[0].config.bars[0].slots[0].ability).toBe("pulse");
});

it("shows keybindings without spell names or slot-number labels", () => {
  render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      <ActionSlot slot={{ id: "bar-1-s5", ability: null }} number={5} />
    </Tooltip.Provider>,
  );
  const assigned = screen.getByRole("button", { name: "Slot 1 Pulse" });
  const empty = screen.getByRole("button", { name: "Slot 5 empty" });
  expect(assigned.textContent).toBe("1");
  const icon = assigned.querySelector("img.spell-icon");
  expect(icon?.getAttribute("alt")).toBe("");
  expect(icon?.getAttribute("src")).toContain("pulse-128");
  expect(icon?.getAttribute("srcset")).toContain("pulse-256");
  expect(assigned.querySelector("kbd")?.textContent).toBe("1");
  expect(assigned.querySelector("small")).toBeNull();
  expect(empty.textContent).toBe("·");
  expect(empty.querySelector("small")).toBeNull();
  expect(preferences.get().profiles[0].config.bindings["slot:bar-1-s1"][0]?.code).toBe("Digit1");
});

it("shows shared cooldown and selects quick-bind hover/focus", () => {
  engine.set(snapshot({ cooldown: 0.6 }));
  interaction.set({ ...interaction.get(), quick: true });
  render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
    </Tooltip.Provider>,
  );
  const slot = screen.getByRole("button", { name: "Slot 1 Pulse" });
  expect(screen.getByText("0.6")).toBeTruthy();
  expect(slot.querySelector("kbd")?.textContent).toBe("1");
  expect(slot.querySelector("small")).toBeNull();
  fireEvent.mouseEnter(slot);
  expect(interaction.get().hovered).toBe("bar-1-s1");
  fireEvent.mouseLeave(slot);
  expect(interaction.get().hovered).toBeNull();
  fireEvent.focus(slot);
  expect(interaction.get().hovered).toBe("bar-1-s1");
});

it("tints target failures red and other failures grey, leaving missing targets and empty slots neutral", () => {
  render(
    <Tooltip.Provider>
      <ActionSlot slot={{ id: "bar-1-s1", ability: "pulse" }} number={1} />
      <ActionSlot slot={{ id: "bar-1-s2", ability: null }} number={2} />
    </Tooltip.Provider>,
  );
  const slot = screen.getByRole("button", { name: "Slot 1 Pulse" });
  const empty = screen.getByRole("button", { name: "Slot 2 empty" });
  expect(slot.hasAttribute("data-unusable")).toBe(false);
  act(() => engine.set(snapshot({ selected: false, distance: 7 })));
  expect(slot.hasAttribute("data-unusable")).toBe(false);
  for (const overrides of [
    { distance: 7, cooldown: 0.5, attackStatus: "On cooldown" },
    { attackStatus: "Out of range" },
    { attackStatus: "Line of sight blocked" },
    { won: true },
  ]) {
    act(() => engine.set(snapshot(overrides)));
    expect(slot.getAttribute("data-unusable")).toBe("target");
    expect(empty.hasAttribute("data-unusable")).toBe(false);
  }
  // Synthetic resource status exercises presentation only; resource rules do not exist yet.
  for (const overrides of [
    { cooldown: 0.5, attackStatus: "On cooldown" },
    { attackStatus: "Insufficient resource" },
  ]) {
    act(() => engine.set(snapshot(overrides)));
    expect(slot.getAttribute("data-unusable")).toBe("unavailable");
  }
  act(() => engine.set(snapshot()));
  expect(slot.hasAttribute("data-unusable")).toBe(false);
  expect(slot.querySelector("kbd")?.textContent).toBe("1");
});

it("searches bindings, opens capture, clears alternate entries and cancels conflicts", async () => {
  const user = userEvent.setup();
  render(
    <>
      <BindingsEditor />
      <BindingConflict />
    </>,
  );
  await user.type(screen.getByLabelText("Search actions"), "forward");
  expect(screen.queryByRole("button", { name: "Bind Move backward primary" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Bind Move forward secondary" }));
  expect(interaction.get().capture).toEqual({ action: "forward", entry: 1 });
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  act(() => acceptBinding("back", 1, chord({ code: "KeyW" })));
  expect(screen.getByRole("dialog")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(preferences.get().profiles[0].config.bindings.forward[0]?.code).toBe("KeyW");
});

it("creates and switches profiles and reports invalid imports", async () => {
  const user = userEvent.setup();
  render(<ProfileSettings />);
  await user.type(screen.getByLabelText("Profile name"), "Other");
  await user.click(screen.getByRole("button", { name: "Create" }));
  expect(preferences.get().profiles).toHaveLength(2);
  await user.selectOptions(screen.getByLabelText("Active profile"), "default");
  expect(preferences.get().active).toBe("default");
  await user.type(screen.getByLabelText("Profile text"), "invalid");
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(screen.getByRole("status").textContent).toBe("That is not a profile file.");
});

it("adds and removes bounded bars and cleans stale bindings", async () => {
  const user = userEvent.setup();
  render(<BarSettings />);
  await user.click(screen.getByRole("button", { name: "Add action bar" }));
  const bar = preferences.get().profiles[0].config.bars[1];
  expect(preferences.get().profiles[0].config.bindings[`slot:${bar.slots[0].id}`]).toEqual([
    null,
    null,
  ]);
  await user.click(screen.getByRole("button", { name: "Remove bar 2" }));
  expect(preferences.get().profiles[0].config.bindings[`slot:${bar.slots[0].id}`]).toBeUndefined();
});

it("renders actionable startup errors and a failed-character fallback notice", () => {
  error.set("Missing WASM");
  const { rerender } = render(<Loading />);
  expect(screen.getByRole("alert").textContent).toContain("Missing WASM");
  expect(screen.getByRole("button", { name: "Reload" })).toBeTruthy();
  act(() => {
    error.set("");
    engine.set(snapshot({ character: { status: "failed" } }));
  });
  rerender(<Loading />);
  expect(screen.getByRole("status").textContent).toContain("stand-in");
});

it("keeps the loading screen over the arena until render warmup settles", () => {
  const warming = { phase: "warming" as const, ready: false, pending: 0, timedOut: false };
  act(() => {
    error.set("");
    engine.set(snapshot({ frames: 500, startup: { ...warming, phase: "assets" } }));
  });
  const { rerender } = render(<Loading />);
  const bar = () => screen.getByRole("progressbar", { name: "Loading the arena" });
  expect(bar().getAttribute("aria-valuetext")).toBe("Loading characters and textures, 40%");
  act(() => engine.set(snapshot({ frames: 520, startup: { ...warming, warm: 0.5 } })));
  rerender(<Loading />);
  expect(screen.getByRole("region", { name: "Arena startup" })).toBeTruthy();
  expect(bar().getAttribute("aria-valuetext")).toBe("Preparing the graphics, 90%");
  // A sweep that starts over never moves the bar back.
  act(() => engine.set(snapshot({ frames: 540, startup: { ...warming, warm: 0.1 } })));
  rerender(<Loading />);
  expect(bar().getAttribute("aria-valuenow")).toBe("90");
  // Nothing says it is a single-opponent, offline experiment any more.
  expect(screen.queryByText(/One opponent|No multiplayer|experiment/)).toBeNull();
  act(() =>
    engine.set(snapshot({ frames: 560, startup: { ...warming, phase: "ready", ready: true } })),
  );
  rerender(<Loading />);
  expect(screen.queryByRole("region", { name: "Arena startup" })).toBeNull();
});

it("focus frame follows live health independently of actual target selection", async () => {
  engine.set(snapshot({ selected: false }));
  render(<Frames />);
  const opponent = screen.getByRole("button", { name: "Target Enemy Bot" });
  expect(fireEvent.contextMenu(opponent)).toBe(false);
  expect(focus.get()).toBe("practice-opponent");
  expect(input.select).toBe(false);
  act(() =>
    engine.set(snapshot({ selected: false, target: { ...snapshot().target, health: 50 } })),
  );
  expect(screen.queryByRole("region", { name: "target status" })).toBeNull();
  expect(
    within(screen.getByRole("region", { name: "focus status" })).getByText("50/100"),
  ).toBeTruthy();
  expect(within(opponent).getByText("50/100")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Set focus" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Clear focus" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Target focus" })).toBeNull();
  fireEvent.click(opponent);
  expect(input.select).toBe(true);
  act(() => focus.set(null));
  expect(screen.queryByRole("region", { name: "focus status" })).toBeNull();
});

it("guards opponent interactions while editing, blocked, unavailable or stale", () => {
  render(<Frames />);
  const opponent = screen.getByRole("button", { name: "Target Enemy Bot" });
  for (const mode of [{ layout: true }, { quick: true }, { panel: "settings" as const }]) {
    act(() => interaction.set({ ...interaction.get(), ...mode }));
    fireEvent.click(opponent);
    fireEvent.contextMenu(opponent);
    expect(input.select).toBe(false);
    expect(focus.get()).toBeNull();
    act(() => interaction.set({ ...interaction.get(), layout: false, quick: false, panel: null }));
  }
  interactEntity("missing", "focus");
  expect(focus.get()).toBeNull();
  act(() => engine.set(null));
  interactEntity("practice-opponent", "target");
  expect(input.select).toBe(false);
});

it("adds opponent placement to older profiles without moving saved frames", () => {
  const defaults = defaultConfig();
  // The target sits right of the player frame, a little lower (below the
  // queue bar; tests/unit/default-layout.test.mjs checks the overlaps), and
  // above the team list.
  expect(defaults.frames.target.y).toBeGreaterThan(defaults.frames.player.y);
  expect(defaults.frames.target.y).toBeLessThan(defaults.frames.team.y);
  expect(defaults.frames.player.x).toBeLessThan(defaults.frames.target.x);
  expect(defaults.frames.focus.x).toBeGreaterThan(defaults.frames.target.x);
  expect(defaults.frames.focus.x).toBeLessThan(defaults.frames.opponents.x);
  const saved = {
    player: { ...defaults.frames.player, x: 0.2 },
    target: defaults.frames.target,
    focus: defaults.frames.focus,
  };
  const restored = validateConfig({ ...defaults, frames: saved });
  expect(restored.frames.player).toEqual(saved.player);
  expect(restored.frames.opponents).toEqual(defaults.frames.opponents);
});

it("edits visibility and scale, previews hidden frames and resets selected layout", async () => {
  const user = userEvent.setup();
  render(
    <>
      <LayoutSettings />
      <Frames />
    </>,
  );
  await user.click(screen.getByRole("button", { name: "Edit layout" }));
  await user.click(screen.getByRole("button", { name: "Edit player" }));
  expect(selectedLayout.get()).toBe("player");
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.queryByLabelText("X anchor offset")).toBeNull();
  await user.click(screen.getByLabelText("Visible"));
  expect(preferences.get().profiles[0].config.frames.player.visible).toBe(false);
  fireEvent.change(screen.getByLabelText(/Scale/), { target: { value: "1.5" } });
  expect(preferences.get().profiles[0].config.frames.player.scale).toBe(1.5);
  await user.click(screen.getByRole("button", { name: "Reset selected" }));
  expect(preferences.get().profiles[0].config.frames.player.scale).toBe(1);
  expect(preferences.get().profiles[0].config.frames.player.visible).toBe(true);
  await user.click(screen.getByRole("button", { name: "Done" }));
  expect(interaction.get().layout).toBe(false);
});

it("sizes every HUD frame by the interface scale without changing their own", async () => {
  const user = userEvent.setup();
  render(
    <Tooltip.Provider>
      <LayoutSettings />
      <Frames />
      <ActionBars />
    </Tooltip.Provider>,
  );
  await user.click(screen.getByRole("button", { name: "Edit layout" }));
  const player = screen.getByRole("button", { name: "Edit player" });
  const bar = screen.getByRole("button", { name: "Edit bar-1" });
  expect(player.style.transform).toBe("scale(1)");
  // Settings → General has the one control for it (ADR 0198).
  expect(screen.queryByLabelText(/Interface scale/)).toBeNull();
  act(() => updateConfig((c) => ({ ...c, uiScale: 1.25 })));
  expect(player.style.transform).toBe("scale(1.25)");
  // The default bars are drawn at 85%.
  expect(bar.style.transform).toBe("scale(1.0625)");
  // A frame's own scale multiplies with it, and is saved as its own.
  await user.click(player);
  fireEvent.change(screen.getByLabelText(/^Scale/), { target: { value: "1.2" } });
  expect(preferences.get().profiles[0].config.frames.player.scale).toBe(1.2);
  expect(player.style.transform).toBe("scale(1.5)");
});

it("hides and shows each unit frame's portrait from the layout editor", async () => {
  const user = userEvent.setup();
  render(
    <>
      <LayoutSettings />
      <Frames />
    </>,
  );
  await user.click(screen.getByRole("button", { name: "Edit layout" }));
  const target = screen.getByRole("button", { name: "Edit target" });
  await user.click(target);
  const toggle = screen.getByLabelText("Show portrait") as HTMLInputElement;
  expect(toggle.checked).toBe(true);
  await user.click(toggle);
  expect(preferences.get().profiles[0].config.frames.target.portrait).toBe(false);
  expect(preferences.get().profiles[0].config.frames.player.portrait).toBe(true);
  expect(target.querySelector(".unit-frame")?.classList).toContain("bare");
  await user.click(screen.getByRole("button", { name: "Reset selected" }));
  expect(preferences.get().profiles[0].config.frames.target.portrait).toBe(true);
});

it("fades action bar backgrounds in the layout editor; unit frames wear their art", async () => {
  const user = userEvent.setup();
  render(
    <Tooltip.Provider>
      <LayoutSettings />
      <Frames />
      <ActionBars />
    </Tooltip.Provider>,
  );
  await user.click(screen.getByRole("button", { name: "Edit layout" }));
  await user.click(screen.getByRole("button", { name: "Edit player" }));
  expect(screen.queryByLabelText(/Background opacity/)).toBeNull();
  const bar = screen.getByRole("button", { name: "Edit bar-1" });
  expect(bar.style.getPropertyValue("--hud-background")).toBe("0%");
  expect(bar.dataset.background).toBe("none");
  await user.click(bar);
  fireEvent.change(screen.getByLabelText(/Background opacity/), { target: { value: "0.2" } });
  expect(preferences.get().profiles[0].config.bars[0].layout.background).toBe(0.2);
  expect(bar.style.getPropertyValue("--hud-background")).toBe("20%");
  expect(bar.dataset.background).toBeUndefined();
  await user.click(screen.getByRole("button", { name: "Reset selected" }));
  expect(preferences.get().profiles[0].config.bars[0].layout.background).toBe(0);
  expect(bar.dataset.background).toBe("none");
});

it("shows sample frames without selection/focus and drags the whole selected frame", () => {
  engine.set(snapshot({ selected: false }));
  interaction.set({ ...interaction.get(), layout: true });
  render(<Frames />);
  // Health, resource and the arena class's second resource on all eight.
  expect(screen.getAllByRole("meter")).toHaveLength(24);
  expect(document.querySelectorAll(".unit-frame .second-resource")).toHaveLength(8);
  expect(screen.getByRole("button", { name: "Edit opponents" })).toBeTruthy();
  const frame = screen.getByRole("button", { name: "Edit target" });
  const before = preferences.get().profiles[0].config.frames.target;
  fireEvent.pointerDown(frame, { button: 0, clientX: 600, clientY: 120, pointerId: 1 });
  expect(selectedLayout.get()).toBe("target");
  fireEvent.pointerMove(frame, { clientX: 400, clientY: 220, pointerId: 1 });
  expect(preferences.get().profiles[0].config.frames.target).toBe(before);
  fireEvent.pointerUp(frame, { pointerId: 1 });
  expect(preferences.get().profiles[0].config.frames.target.x).toBeLessThan(before.x);
  expect(preferences.get().profiles[0].config.frames.target.y).toBeGreaterThan(before.y);
  expect(screen.queryByRole("button", { name: "Move target" })).toBeNull();
});

it("moves the layout editor window by its title without changing a frame layout", () => {
  interaction.set({ ...interaction.get(), layout: true });
  render(<LayoutToolbar />);
  const window = screen.getByRole("complementary", { name: "Layout editor" });
  const title = screen.getByRole("button", { name: "Move Layout editor" });
  const before = window.style.left;
  const frames = preferences.get().profiles[0].config.frames;
  fireEvent.pointerDown(title, { button: 0, clientX: 400, clientY: 50, pointerId: 1 });
  fireEvent.pointerMove(title, { clientX: 500, clientY: 80, pointerId: 1 });
  fireEvent.pointerUp(title, { pointerId: 1 });
  expect(window.style.left).not.toBe(before);
  expect(preferences.get().profiles[0].config.frames).toBe(frames);
});

it("says where the profiles are saved", () => {
  preferenceSyncStatus.set("off");
  render(<ProfileSettings />);
  expect(screen.getByText("Saved in this browser.")).toBeTruthy();
  act(() => preferenceSyncStatus.set("saved"));
  expect(screen.getByText("Saved to your account.")).toBeTruthy();
  act(() => preferenceSyncStatus.set("full"));
  expect(screen.getByText(/Delete some here/)).toBeTruthy();
  act(() => preferenceSyncStatus.set("off"));
});
