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

it("searches every section, and opens one from its results", () => {
  render(<Settings />);
  const field = screen.getByRole<HTMLInputElement>("searchbox", { name: "Search settings" });
  const search = (value: string) => fireEvent.change(field, { target: { value } });
  search("master volume");
  expect(screen.getByLabelText("Master volume")).toBeTruthy();
  expect(screen.queryByLabelText("Effects volume")).toBeNull();
  expect(screen.queryByLabelText("Interface scale")).toBeNull();
  // A group's name finds all its settings; keys are found by action or key.
  search("cooldowns");
  expect(screen.getByLabelText("Show cooldown numbers")).toBeTruthy();
  search("autorun");
  expect(screen.getByRole("button", { name: "Bind Autorun primary" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Bind Jump primary" })).toBeNull();
  search("zzz");
  expect(screen.getByText("No setting matches “zzz”.")).toBeTruthy();
  search("volume");
  const sound = screen.getByRole("region", { name: "Sound" });
  fireEvent.click(within(sound).getByRole("button", { name: "Sound" }));
  expect(field.value).toBe("");
  expect(screen.getByRole("heading", { name: "Sound" })).toBeTruthy();
  expect(screen.getByLabelText("Effects volume")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "General" }));
});

it("chooses the font, saved with the profile", () => {
  render(<Settings />);
  fireEvent.change(screen.getByLabelText("Font"), { target: { value: "cinzel" } });
  expect(config().font).toBe("cinzel");
});
