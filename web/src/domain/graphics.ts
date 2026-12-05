export interface GraphicsPreferences {
  version: 1;
  antialiasing: "off" | "msaa4";
  modelDetail: "low" | "high";
  bloom: boolean;
  shadows: boolean;
}

export const defaultGraphics: GraphicsPreferences = {
  version: 1,
  antialiasing: "msaa4",
  modelDetail: "high",
  bloom: true,
  shadows: true,
};

export function parseGraphics(value: unknown): GraphicsPreferences | null {
  if (!value || typeof value !== "object") return null;
  const v = value as Record<string, unknown>;
  if (
    v.version !== 1 ||
    (v.antialiasing !== "off" && v.antialiasing !== "msaa4") ||
    (v.modelDetail !== "low" && v.modelDetail !== "high") ||
    (v.bloom !== undefined && typeof v.bloom !== "boolean") ||
    (v.shadows !== undefined && typeof v.shadows !== "boolean")
  )
    return null;
  return {
    version: 1,
    antialiasing: v.antialiasing,
    modelDetail: v.modelDetail,
    bloom: v.bloom !== false,
    // Preferences saved before shadows existed turn them on.
    shadows: v.shadows !== false,
  };
}

// Separate presentation callback, never part of the combat command array.
export function graphicsValues(value: GraphicsPreferences): number[] {
  return [
    value.antialiasing === "msaa4" ? 4 : 1,
    value.modelDetail === "high" ? 1 : 0,
    value.bloom ? 1 : 0,
    value.shadows ? 1 : 0,
  ];
}
