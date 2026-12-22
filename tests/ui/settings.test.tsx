import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { Settings } from "../../web/src/features/settings/Settings";
import { BindingsEditor } from "../../web/src/features/keybindings/BindingsEditor";
import { initial } from "../../web/src/domain/preferences/schema";
import { config, persistence, preferences } from "../../web/src/state/config";

beforeEach(() => preferences.set(initial()));
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

it("lists the sections in groups, marks the current one and remembers it", () => {
  const { unmount } = render(<Settings />);
  const nav = screen.getByRole("navigation", { name: "Settings sections" });
  for (const group of ["Interface", "Game"])
    expect(within(nav).getByRole("heading", { name: group })).toBeTruthy();
  const tab = (name: string) => within(nav).getByRole("button", { name });
  expect(tab("General").getAttribute("aria-current")).toBe("true");
  expect(screen.getByRole("region", { name: "General" })).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Interface scale"), { target: { value: "1.2" } });
  expect(config().uiScale).toBe(1.2);
  fireEvent.click(tab("Keybindings"));
  expect(tab("Keybindings").getAttribute("aria-current")).toBe("true");
  expect(tab("General").getAttribute("aria-current")).toBeNull();
  expect(screen.getByRole("heading", { name: "Keybindings" })).toBeTruthy();
  unmount();
  // Opened again: the section last used.
  render(<Settings />);
  expect(screen.getByRole("button", { name: "Keybindings" }).getAttribute("aria-current")).toBe(
    "true",
  );
  fireEvent.click(screen.getByRole("button", { name: "General" }));
});

it("groups the keybindings, names the slots by bar and spell, and filters them", () => {
  render(<BindingsEditor />);
  const table = screen.getByRole("table", { name: "Keybindings" });
  for (const group of ["Movement", "Targeting and combat", "Interface", "Action bar 1"])
    expect(within(table).getByRole("heading", { name: group })).toBeTruthy();
  expect(screen.getByRole("rowheader", { name: "Bar 1 · Slot 1 (Pulse)" })).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Bind Bar 1 · Slot 1 (Pulse) primary" }).textContent,
  ).toBe("1");
  // Unbound keys show a dash and cannot be cleared.
  expect(screen.getByRole("button", { name: "Bind Move forward secondary" }).textContent).toBe("—");
  expect(
    (screen.getByRole("button", { name: "Clear Move forward secondary" }) as HTMLButtonElement)
      .disabled,
  ).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Targeting" }));
  expect(screen.queryByText("Move forward")).toBeNull();
  expect(screen.getByText("Next enemy (in front)")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "All" }));
  // Searching by a key finds what it is bound to.
  fireEvent.change(screen.getByLabelText("Search actions"), { target: { value: "tab" } });
  expect(screen.getAllByRole("row").filter((r) => r.className === "binding-row")).toHaveLength(1);
  expect(screen.getByText("Next enemy (in front)")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Search actions"), { target: { value: "zzz" } });
  expect(screen.getByText(/No action matches/)).toBeTruthy();
});
