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
  /** How much heavy spells shake the view, in percent; absent until the
   * player chooses (`cameraShakePercent`). No preset sets it. */
  cameraShake?: number | undefined;
  /** The camera's field of view: degrees across a 16:9 screen; absent
   * until the player chooses (`fieldOfViewDegrees`). No preset sets it. */
  fieldOfView?: number | undefined;
}

/** The camera shake setting's range. */
export const CAMERA_SHAKE = { min: 0, max: 100, step: 5, initial: 100 } as const;

/** The field of view setting's range, in degrees across a 16:9 screen (a
 * wider screen sees more at the sides). Must match `field_of_view.rs`. */
export const FIELD_OF_VIEW = { min: 50, max: 110, step: 1, initial: 90 } as const;

/** The field of view in effect: the player's choice, else the default. */
export function fieldOfViewDegrees(value: GraphicsPreferences) {
  return value.fieldOfView ?? FIELD_OF_VIEW.initial;
}

/** The camera shake in effect: the player's choice, else full, or none when
 * the system asks for reduced motion. */
export function cameraShakePercent(value: GraphicsPreferences, reducedMotion: boolean) {
  return value.cameraShake ?? (reducedMotion ? CAMERA_SHAKE.min : CAMERA_SHAKE.initial);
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
  // One odd number is not worth losing the rest over: it reads as unchosen.
  const shake = v.cameraShake;
  const cameraShake =
    typeof shake === "number" && shake >= CAMERA_SHAKE.min && shake <= CAMERA_SHAKE.max
      ? Math.round(shake)
      : undefined;
  const fov = v.fieldOfView;
  const fieldOfView =
    typeof fov === "number" && fov >= FIELD_OF_VIEW.min && fov <= FIELD_OF_VIEW.max
      ? Math.round(fov)
      : undefined;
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
    ...(cameraShake !== undefined && { cameraShake }),
    ...(fieldOfView !== undefined && { fieldOfView }),
  };
}

// Separate presentation callback, never part of the combat command array.
// The first four values are the original callback, so an older engine reads
// them unchanged; the engine reads the appended ones when present.
export function graphicsValues(value: GraphicsPreferences, reducedMotion = false): number[] {
  return [
    value.antialiasing === "msaa4" ? 4 : 1,
    value.modelDetail === "high" ? 1 : 0,
    value.bloom ? 1 : 0,
    value.shadows === "off" ? 0 : 1,
    antialiasingModes.indexOf(value.antialiasing),
    shadowQualities.indexOf(value.shadows),
    value.ambientOcclusion ? 1 : 0,
    cameraShakePercent(value, reducedMotion),
    fieldOfViewDegrees(value),
  ];
}
