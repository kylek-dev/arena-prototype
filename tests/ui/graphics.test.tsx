import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import fieldOfViewSource from "../../crates/arena-client/src/field_of_view.rs?raw";
import {
  cameraShakePercent,
  defaultGraphics,
  FIELD_OF_VIEW,
  graphicsPresetOf,
  graphicsValues,
  parseGraphics,
  presetGraphics,
  supportsAntialiasing,
  weatherOf,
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

// Values: [samples, detail, bloom, shadows on, antialiasing, shadow quality, occlusion,
// camera shake %, field of view °, weather full].
const HIGH = [4, 1, 1, 1, 3, 3, 1, 100, 90, 1];

it("opens Graphics from settings and applies, persists and resets quality", () => {
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  expect(readGraphics()).toEqual(HIGH);
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("high");
  fireEvent.change(screen.getByLabelText("Anti-aliasing"), {
    target: { value: "off" },
  });
  expect(readGraphics()).toEqual([1, 1, 1, 1, 0, 3, 1, 100, 90, 1]);
  expect(graphicsValues(loadGraphics(localStorage))).toEqual([1, 1, 1, 1, 0, 3, 1, 100, 90, 1]);
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("custom");
  fireEvent.click(screen.getByRole("checkbox", { name: "Bloom" }));
  expect(readGraphics()).toEqual([1, 1, 0, 1, 0, 3, 1, 100, 90, 1]);
  expect(loadGraphics(localStorage).bloom).toBe(false);
  fireEvent.change(screen.getByLabelText("Shadows"), {
    target: { value: "off" },
  });
  expect(readGraphics()).toEqual([1, 1, 0, 0, 0, 0, 1, 100, 90, 1]);
  expect(loadGraphics(localStorage).shadows).toBe("off");
  fireEvent.click(screen.getByRole("checkbox", { name: "Ambient occlusion" }));
  expect(readGraphics()).toEqual([1, 1, 0, 0, 0, 0, 0, 100, 90, 1]);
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
  expect(readGraphics()).toEqual([1, 1, 0, 1, 1, 1, 0, 100, 90, 1]);
  fireEvent.change(screen.getByLabelText("Preset"), {
    target: { value: "medium" },
  });
  expect(readGraphics()).toEqual([1, 1, 1, 1, 2, 2, 1, 100, 90, 1]);
  fireEvent.change(screen.getByLabelText("Preset"), {
    target: { value: "ultra" },
  });
  expect(readGraphics()).toEqual([1, 1, 1, 1, 4, 4, 1, 100, 90, 1]);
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
    expect(screen.getByText(/TAA is not available/)).toBeTruthy();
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
    '{"version":1,"antialiasing":"off","shadows":"epic"}',
  ]) {
    localStorage.setItem(GRAPHICS_KEY, raw);
    expect(loadGraphics(localStorage)).toEqual(defaultGraphics);
    expect(localStorage.getItem(GRAPHICS_KEY)).toBe(raw);
  }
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
  expect(readGraphics()).toEqual([1, 1, 1, 1, 0, 3, 1, 100, 90, 1]);
  expect(screen.getByText(/could not be saved/)).toBeTruthy();
});

it("keeps the graphics callback separate from combat and rejects invalid updates", () => {
  updateGraphics({ ambientOcclusion: false });
  const low = [4, 1, 1, 1, 3, 3, 0, 100, 90, 1];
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

it("upgrades existing v1 graphics preferences, with the old model detail, without overwriting storage on load", () => {
  const old = JSON.stringify({
    version: 1,
    antialiasing: "off",
    modelDetail: "low",
  });
  localStorage.setItem(GRAPHICS_KEY, old);
  expect(graphicsValues(loadGraphics(localStorage))).toEqual([1, 1, 1, 1, 0, 3, 1, 100, 90, 1]);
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

it("sets camera shake, saves it and leaves the preset alone", () => {
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  const slider = screen.getByLabelText("Camera shake") as HTMLInputElement;
  expect([slider.value, slider.min, slider.max]).toEqual(["100", "0", "100"]);
  // Nothing is stored as the player's choice until they make one.
  expect(graphics.get().cameraShake).toBeUndefined();
  fireEvent.change(slider, { target: { value: "35" } });
  expect(readGraphics()).toEqual([...HIGH.slice(0, 7), 35, 90, 1]);
  expect(loadGraphics(localStorage).cameraShake).toBe(35);
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("high");
  fireEvent.change(screen.getByLabelText("Preset"), { target: { value: "low" } });
  expect(readGraphics()[7]).toBe(35);
  fireEvent.change(slider, { target: { value: "0" } });
  expect(readGraphics()[7]).toBe(0);
  fireEvent.click(screen.getByRole("button", { name: "Reset graphics" }));
  expect(readGraphics()).toEqual(HIGH);
  expect(loadGraphics(localStorage).cameraShake).toBeUndefined();
});

it("starts camera shake at none for reduced motion, until the player chooses", () => {
  expect(cameraShakePercent(defaultGraphics, false)).toBe(100);
  expect(cameraShakePercent(defaultGraphics, true)).toBe(0);
  expect(graphicsValues(defaultGraphics, true)[7]).toBe(0);
  for (const cameraShake of [0, 60, 100])
    for (const reduced of [false, true])
      expect(cameraShakePercent({ ...defaultGraphics, cameraShake }, reduced)).toBe(cameraShake);
  // An odd stored number reads as unchosen and keeps the rest.
  for (const cameraShake of [-1, 101, Number.NaN, "50", null]) {
    const parsed = parseGraphics({ ...defaultGraphics, bloom: false, cameraShake });
    expect(parsed).toEqual({ ...defaultGraphics, bloom: false });
  }
});

it("follows the system's reduced motion setting as it changes", async () => {
  const query = { matches: true };
  const asked = vi.fn((_: string) => query);
  vi.stubGlobal("matchMedia", asked);
  vi.resetModules();
  try {
    const state = await import("../../web/src/state/graphics");
    expect(state.readGraphics()[7]).toBe(0);
    query.matches = false;
    expect(state.readGraphics()[7]).toBe(100);
    expect(asked.mock.calls).toEqual([["(prefers-reduced-motion: reduce)"]]);
  } finally {
    vi.unstubAllGlobals();
    vi.resetModules();
  }
});

it("sets the weather, saves it, and follows reduced motion until chosen", () => {
  expect(weatherOf(defaultGraphics, false)).toBe("full");
  expect(weatherOf(defaultGraphics, true)).toBe("reduced");
  // Nothing but the rain and the shake follows the system's setting.
  const [still, moving] = [true, false].map((reduced) => graphicsValues(defaultGraphics, reduced));
  expect(still.flatMap((value, at) => (value === moving[at] ? [] : [at]))).toEqual([7, 9]);
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  const select = screen.getByLabelText("Weather") as HTMLSelectElement;
  expect(select.value).toBe("full");
  expect(graphics.get().weather).toBeUndefined();
  fireEvent.change(select, { target: { value: "reduced" } });
  expect(readGraphics()).toEqual([...HIGH.slice(0, 9), 0]);
  expect(loadGraphics(localStorage).weather).toBe("reduced");
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("high");
  fireEvent.change(screen.getByLabelText("Preset"), { target: { value: "low" } });
  expect(readGraphics()[9]).toBe(0);
  for (const weather of ["full", "reduced"] as const)
    for (const reduced of [false, true])
      expect(weatherOf({ ...defaultGraphics, weather }, reduced)).toBe(weather);
  fireEvent.click(screen.getByRole("button", { name: "Reset graphics" }));
  expect(readGraphics()).toEqual(HIGH);
  expect(loadGraphics(localStorage).weather).toBeUndefined();
  // An odd stored value reads as unchosen and keeps the rest.
  expect(parseGraphics({ ...defaultGraphics, bloom: false, weather: "storm" })).toEqual({
    ...defaultGraphics,
    bloom: false,
  });
});

it("sets the field of view, 90 degrees until chosen, and resets it", () => {
  render(<Settings />);
  fireEvent.click(screen.getByRole("button", { name: "Graphics" }));
  const slider = screen.getByLabelText("Field of view") as HTMLInputElement;
  expect([slider.value, slider.min, slider.max]).toEqual(["90", "50", "90"]);
  expect(graphics.get().fieldOfView).toBeUndefined();
  fireEvent.change(slider, { target: { value: "75" } });
  expect(readGraphics()[8]).toBe(75);
  expect(loadGraphics(localStorage).fieldOfView).toBe(75);
  expect((screen.getByLabelText("Preset") as HTMLSelectElement).value).toBe("high");
  fireEvent.click(screen.getByRole("button", { name: "Reset graphics" }));
  expect(readGraphics()).toEqual(HIGH);
  expect(loadGraphics(localStorage).fieldOfView).toBeUndefined();
  // An odd stored number reads as unchosen and keeps the rest.
  for (const fieldOfView of [49, 91, Number.NaN, "90", null])
    expect(parseGraphics({ ...defaultGraphics, bloom: false, fieldOfView })).toEqual({
      ...defaultGraphics,
      bloom: false,
    });
  // The engine's range and default are the same numbers.
  for (const [name, value] of Object.entries({
    MIN_DEGREES: FIELD_OF_VIEW.min,
    MAX_DEGREES: FIELD_OF_VIEW.max,
    DEFAULT_DEGREES: FIELD_OF_VIEW.initial,
  }))
    expect(fieldOfViewSource).toContain(`pub const ${name}: f32 = ${value}.0;`);
});
