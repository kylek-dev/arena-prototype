import type { Renderer } from "./renderer";

// Device-local presentation preferences (ADR 0069). Version 1 has grown by
// optional fields only: preferences saved before a field existed load with
// that field's default, so a saved choice is never lost to an upgrade.

export type Antialiasing = "off" | "fxaa" | "smaa" | "msaa4" | "taa";
export type ShadowQuality = "off" | "low" | "medium" | "high" | "ultra";
export type GraphicsPreset = "low" | "medium" | "high" | "ultra";

export interface GraphicsPreferences {
  version: 1;
  antialiasing: Antialiasing;
  modelDetail: "low" | "high";
  bloom: boolean;
  shadows: ShadowQuality;
  ambientOcclusion: boolean;
}

export const antialiasingModes: readonly Antialiasing[] = ["off", "fxaa", "smaa", "msaa4", "taa"];
export const shadowQualities: readonly ShadowQuality[] = ["off", "low", "medium", "high", "ultra"];

export const defaultGraphics: GraphicsPreferences = {
  version: 1,
  antialiasing: "msaa4",
  modelDetail: "high",
  bloom: true,
  shadows: "high",
  ambientOcclusion: true,
};

/** Whether the loaded renderer can draw a mode. TAA needs depth and motion
 * prepasses that Bevy's WebGL2 backend cannot read back; that build draws
 * MSAA in its place. An unknown renderer (before the engine loads) offers
 * everything. */
export function supportsAntialiasing(mode: Antialiasing, renderer: Renderer | undefined) {
  return mode !== "taa" || renderer !== "webgl2";
}

const presets: Record<GraphicsPreset, Omit<GraphicsPreferences, "version">> = {
  low: {
    antialiasing: "fxaa",
    modelDetail: "low",
    bloom: false,
    shadows: "low",
    ambientOcclusion: false,
  },
  medium: {
    antialiasing: "smaa",
    modelDetail: "high",
    bloom: true,
    shadows: "medium",
    ambientOcclusion: true,
  },
  high: {
    antialiasing: "msaa4",
    modelDetail: "high",
    bloom: true,
    shadows: "high",
    ambientOcclusion: true,
  },
  ultra: {
    antialiasing: "taa",
    modelDetail: "high",
    bloom: true,
    shadows: "ultra",
    ambientOcclusion: true,
  },
};

export const graphicsPresets: readonly GraphicsPreset[] = ["low", "medium", "high", "ultra"];

/** A preset's settings for this renderer: Ultra on WebGL2 keeps MSAA. */
export function presetGraphics(
  preset: GraphicsPreset,
  renderer: Renderer | undefined,
): GraphicsPreferences {
  const value = { version: 1 as const, ...presets[preset] };
  if (!supportsAntialiasing(value.antialiasing, renderer)) value.antialiasing = "msaa4";
  return value;
}

/** Which preset the preferences match, or "custom". */
export function graphicsPresetOf(
  value: GraphicsPreferences,
  renderer: Renderer | undefined,
): GraphicsPreset | "custom" {
  return (
    graphicsPresets.find((preset) => {
      const candidate = presetGraphics(preset, renderer);
      return (Object.keys(candidate) as (keyof GraphicsPreferences)[]).every(
        (key) => candidate[key] === value[key],
      );
    }) ?? "custom"
  );
}

export function parseGraphics(value: unknown): GraphicsPreferences | null {
  if (!value || typeof value !== "object") return null;
  const v = value as Record<string, unknown>;
  if (
    v.version !== 1 ||
    !antialiasingModes.includes(v.antialiasing as Antialiasing) ||
    (v.modelDetail !== "low" && v.modelDetail !== "high") ||
    (v.bloom !== undefined && typeof v.bloom !== "boolean") ||
    (v.shadows !== undefined &&
      typeof v.shadows !== "boolean" &&
      !shadowQualities.includes(v.shadows as ShadowQuality)) ||
    (v.ambientOcclusion !== undefined && typeof v.ambientOcclusion !== "boolean")
  )
    return null;
  return {
    version: 1,
    antialiasing: v.antialiasing as Antialiasing,
    modelDetail: v.modelDetail,
    bloom: v.bloom !== false,
    // Preferences saved before shadows existed turn them on; those saved
    // when shadows were on or off keep that at the quality shipped then.
    shadows:
      typeof v.shadows === "string"
        ? (v.shadows as ShadowQuality)
        : v.shadows === false
          ? "off"
          : "high",
    ambientOcclusion: v.ambientOcclusion !== false,
  };
}

// Separate presentation callback, never part of the combat command array.
// The first four values are the original callback, so an older engine reads
// them unchanged; the engine reads the appended ones when present.
export function graphicsValues(value: GraphicsPreferences): number[] {
  return [
    value.antialiasing === "msaa4" ? 4 : 1,
    value.modelDetail === "high" ? 1 : 0,
    value.bloom ? 1 : 0,
    value.shadows === "off" ? 0 : 1,
    antialiasingModes.indexOf(value.antialiasing),
    shadowQualities.indexOf(value.shadows),
    value.ambientOcclusion ? 1 : 0,
  ];
}
