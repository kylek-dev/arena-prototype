import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  defaultGraphics,
  graphicsPresetOf,
  graphicsValues,
  parseGraphics,
  presetGraphics,
  supportsAntialiasing,
} from "../../web/src/domain/graphics";
import { Settings } from "../../web/src/features/settings/Settings";
import {
  GRAPHICS_KEY,
  graphics,
  graphicsSaveError,
  loadGraphics,
  readGraphics,
  updateGraphics,
} from "../../web/src/state/graphics";

beforeEach(() => {
  localStorage.removeItem(GRAPHICS_KEY);
  graphics.set({ ...defaultGraphics });
  graphicsSaveError.set("");
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

// Values: [samples, detail, bloom, shadows on, antialiasing, shadow quality, occlusion].
const HIGH = [4, 1, 1, 1, 3, 3, 1];

it("opens Graphics from settings and applies, persists and resets quality", () => {
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  expect(readGraphics()).toEqual(HIGH);
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("high");
  fireEvent.change(screen.getByLabelText("Anti-aliasing"), {
    target: { value: "off" },
  });
  fireEvent.change(screen.getByLabelText("Model detail"), {
    target: { value: "low" },
  });
  expect(readGraphics()).toEqual([1, 0, 1, 1, 0, 3, 1]);
  expect(graphicsValues(loadGraphics(localStorage))).toEqual([1, 0, 1, 1, 0, 3, 1]);
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("custom");
  fireEvent.click(screen.getByRole("checkbox", { name: "Weapon glow (bloom)" }));
  expect(readGraphics()).toEqual([1, 0, 0, 1, 0, 3, 1]);
  expect(loadGraphics(localStorage).bloom).toBe(false);
  fireEvent.change(screen.getByLabelText("Shadows"), {
    target: { value: "off" },
  });
  expect(readGraphics()).toEqual([1, 0, 0, 0, 0, 0, 1]);
  expect(loadGraphics(localStorage).shadows).toBe("off");
  fireEvent.click(screen.getByRole("checkbox", { name: "Ambient occlusion" }));
  expect(readGraphics()).toEqual([1, 0, 0, 0, 0, 0, 0]);
  fireEvent.click(screen.getByRole("button", { name: "Reset graphics" }));
  expect(loadGraphics(localStorage)).toEqual(defaultGraphics);
  expect(readGraphics()).toEqual(HIGH);
});

it("applies each preset in one step, and Ultra keeps MSAA on WebGL2", () => {
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  fireEvent.change(screen.getByLabelText("Preset"), {
    target: { value: "low" },
  });
  expect(graphics.get()).toEqual(presetGraphics("low", undefined));
  expect(readGraphics()).toEqual([1, 0, 0, 1, 1, 1, 0]);
  fireEvent.change(screen.getByLabelText("Preset"), {
    target: { value: "medium" },
  });
  expect(readGraphics()).toEqual([1, 1, 1, 1, 2, 2, 1]);
  fireEvent.change(screen.getByLabelText("Preset"), {
    target: { value: "ultra" },
  });
  expect(readGraphics()).toEqual([1, 1, 1, 1, 4, 4, 1]);
  expect(presetGraphics("ultra", "webgl2").antialiasing).toBe("msaa4");
  expect(presetGraphics("ultra", "webgpu").antialiasing).toBe("taa");
  expect(graphicsPresetOf(presetGraphics("ultra", "webgl2"), "webgl2")).toBe("ultra");
  expect(graphicsPresetOf(defaultGraphics, "webgl2")).toBe("high");
  expect(supportsAntialiasing("taa", "webgl2")).toBe(false);
  expect(supportsAntialiasing("taa", "webgpu")).toBe(true);
  expect(supportsAntialiasing("smaa", "webgl2")).toBe(true);
});

it("disables TAA when the page runs the WebGL2 build", () => {
  window.arenaShell = { ...window.arenaShell, renderer: "webgl2" };
  try {
    render(<Settings />);
    fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
    const taa = screen.getByRole("option", {
      name: /TAA/,
    }) as HTMLOptionElement;
    expect(taa.disabled).toBe(true);
    expect(screen.getByText(/TAA needs WebGPU/)).toBeTruthy();
  } finally {
    window.arenaShell = { ...window.arenaShell, renderer: undefined };
  }
});

it("rejects malformed and future storage without overwriting it on load", () => {
  for (const raw of [
    "{",
    "null",
    '{"version":2}',
    '{"version":1,"antialiasing":"8x"}',
    '{"version":1,"antialiasing":"off","modelDetail":"low","shadows":"epic"}',
  ]) {
    localStorage.setItem(GRAPHICS_KEY, raw);
    expect(loadGraphics(localStorage)).toEqual(defaultGraphics);
    expect(localStorage.getItem(GRAPHICS_KEY)).toBe(raw);
  }
  expect(parseGraphics({ ...defaultGraphics, modelDetail: null })).toBeNull();
  expect(parseGraphics({ ...defaultGraphics, antialiasing: 4 })).toBeNull();
  expect(parseGraphics({ ...defaultGraphics, ambientOcclusion: "yes" })).toBeNull();
  expect(
    loadGraphics({
      getItem: () => {
        throw new Error("denied");
      },
    }),
  ).toEqual(defaultGraphics);
});

it("still applies settings when storage fails and shows the failure", () => {
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  fireEvent.change(screen.getByLabelText("Anti-aliasing"), {
    target: { value: "off" },
  });
  expect(readGraphics()).toEqual([1, 1, 1, 1, 0, 3, 1]);
  expect(screen.getByRole("status").textContent).toContain("could not be saved");
});

it("keeps the graphics callback separate from combat and rejects invalid updates", () => {
  updateGraphics({ modelDetail: "low" });
  const low = [4, 0, 1, 1, 3, 3, 1];
  expect(readGraphics()).toEqual(low);
  // Runtime boundary remains validated even if callers bypass TypeScript.
  updateGraphics({ antialiasing: "invalid" as "off" });
  expect(readGraphics()).toEqual(low);
  updateGraphics({ bloom: "invalid" as unknown as boolean });
  expect(readGraphics()).toEqual(low);
  updateGraphics({ shadows: "invalid" as "off" });
  expect(readGraphics()).toEqual(low);
  updateGraphics({ ambientOcclusion: "invalid" as unknown as boolean });
  expect(readGraphics()).toEqual(low);
});

it("upgrades existing v1 graphics preferences without overwriting storage on load", () => {
  const old = JSON.stringify({
    version: 1,
    antialiasing: "off",
    modelDetail: "low",
  });
  localStorage.setItem(GRAPHICS_KEY, old);
  expect(graphicsValues(loadGraphics(localStorage))).toEqual([1, 0, 1, 1, 0, 3, 1]);
  expect(localStorage.getItem(GRAPHICS_KEY)).toBe(old);
  expect(parseGraphics({ ...defaultGraphics, bloom: null })).toBeNull();
  // Shadows saved as on/off keep that, at the quality shipped then.
  for (const [saved, quality] of [
    [true, "high"],
    [false, "off"],
  ] as const) {
    const v1 = {
      version: 1,
      antialiasing: "msaa4",
      modelDetail: "high",
      shadows: saved,
    };
    expect(parseGraphics(v1)?.shadows).toBe(quality);
  }
});
