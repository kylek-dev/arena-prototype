import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { LayoutToolbar } from "../../web/src/features/layout-editor/LayoutSettings";
import { Settings } from "../../web/src/features/settings/Settings";
import { useStore } from "../../web/src/state/store";
import { config, persistence, preferences } from "../../web/src/state/config";
import { layoutReturn } from "../../web/src/state/layout-return";
import { interaction, selectedLayout, setMode } from "../../web/src/state/session";
import { openTab } from "./tabs";

/** Settings while its panel is open and the layout editor while it is on,
 * as the app shows them. */
function Screen() {
  const panel = useStore(interaction, (s) => s.panel);
  return (
    <>
      {panel === "settings" && <Settings />}
      <LayoutToolbar />
    </>
  );
}

beforeEach(() => {
  preferences.set(initial());
  selectedLayout.set(null);
  interaction.set({ panel: "settings", quick: false, layout: false, hovered: null, capture: null });
});
afterEach(() => {
  cleanup();
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  clearTimeout(persistence.timer);
});

it("opens the layout editor from Settings → Action bars and comes back to it", () => {
  render(<Screen />);
  fireEvent.click(screen.getByRole("button", { name: "Action bars" }));
  fireEvent.click(screen.getByRole("button", { name: "Edit layout" }));
  expect(interaction.get().panel).toBeNull();
  expect(interaction.get().layout).toBe(true);
  expect(screen.queryByRole("navigation", { name: "Settings sections" })).toBeNull();
  const editor = screen.getByRole("complementary", { name: "Layout editor" });
  expect(editor.classList.contains("layout-editor-window")).toBe(true);

  fireEvent.click(screen.getByRole("button", { name: "Back to settings" }));
  expect(interaction.get()).toMatchObject({ panel: "settings", layout: false });
  expect(screen.queryByRole("complementary", { name: "Layout editor" })).toBeNull();
  expect(screen.getByRole("button", { name: "Action bars" }).getAttribute("aria-current")).toBe(
    "true",
  );
  expect(layoutReturn.get()).toBeNull();
});

it("reopens Settings on the section the editor came from", () => {
  const { unmount } = render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Action bars" }));
  fireEvent.click(screen.getByRole("button", { name: "Edit layout" }));
  unmount();
  // Settings is gone while the editor is open; the way back restores it.
  render(<Screen />);
  fireEvent.click(screen.getByRole("button", { name: "Back to settings" }));
  expect(screen.getByRole("heading", { name: "Action bars" })).toBeTruthy();
});

it("offers no way back when the editor is opened another way, or after it closes", () => {
  interaction.set({ ...interaction.get(), panel: null });
  setMode("layout");
  render(<Screen />);
  expect(screen.getByRole("complementary", { name: "Layout editor" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Back to settings" })).toBeNull();
  layoutReturn.set("bars");
  act(() => setMode("layout")); // closed by the key or its ×
  expect(layoutReturn.get()).toBeNull();
});

it("adds and removes action bars from the layout editor", () => {
  interaction.set({ ...interaction.get(), panel: null });
  setMode("layout");
  render(<Screen />);
  const start = config().bars.length;
  openTab("Action bars");
  const add = screen.getByRole("button", { name: "Add bar" });
  while (config().bars.length < 4) fireEvent.click(add);
  expect((add as HTMLButtonElement).disabled).toBe(true);
  expect(config().bars.length).toBe(4);
  expect(config().bars.length).toBeGreaterThan(start);

  // The selected bar goes first, and its selection with it.
  const second = config().bars[1].id;
  act(() => selectedLayout.set(second));
  fireEvent.click(screen.getByRole("button", { name: "Remove bar 2" }));
  expect(config().bars.map((b) => b.id)).not.toContain(second);
  expect(selectedLayout.get()).toBeNull();
  // Otherwise the last; the keys of its slots go too.
  const last = config().bars[2];
  fireEvent.click(screen.getByRole("button", { name: "Remove bar 3" }));
  expect(config().bars.map((b) => b.id)).not.toContain(last.id);
  for (const slot of last.slots) expect(config().bindings[`slot:${slot.id}`]).toBeUndefined();
  while (config().bars.length > 1)
    fireEvent.click(screen.getByRole("button", { name: /^Remove bar/ }));
  expect((screen.getByRole("button", { name: "Remove bar 1" }) as HTMLButtonElement).disabled).toBe(
    true,
  );
});
