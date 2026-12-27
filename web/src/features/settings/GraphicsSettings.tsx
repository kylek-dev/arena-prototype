import {
  type Antialiasing,
  CAMERA_SHAKE,
  FIELD_OF_VIEW,
  type GraphicsPreferences,
  type GraphicsPreset,
  type ShadowQuality,
  type Weather,
  cameraShakePercent,
  defaultGraphics,
  fieldOfViewDegrees,
  graphicsPresetOf,
  presetGraphics,
  supportsAntialiasing,
  weatherOf,
} from "../../domain/graphics";
import {
  graphics,
  graphicsSaveError,
  prefersReducedMotion,
  updateGraphics,
} from "../../state/graphics";
import { useStore } from "../../state/store";
import { Check, Group, Row } from "./controls";

const antialiasingOptions: { value: Antialiasing; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "fxaa", label: "FXAA" },
  { value: "smaa", label: "SMAA" },
  { value: "msaa4", label: "4× MSAA (recommended)" },
  { value: "taa", label: "TAA" },
];

const shadowOptions: { value: ShadowQuality; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High (recommended)" },
  { value: "ultra", label: "Ultra" },
];

const weatherOptions: { value: Weather; label: string }[] = [
  { value: "full", label: "Full" },
  { value: "reduced", label: "Reduced" },
];

const presetLabels: Record<GraphicsPreset | "custom", string> = {
  low: "Low",
  medium: "Medium",
  high: "High (recommended)",
  ultra: "Ultra",
  custom: "Custom",
};

export function GraphicsSettings() {
  const preferences = useStore(graphics, (v) => v);
  const error = useStore(graphicsSaveError, (v) => v);
  const renderer = window.arenaShell?.renderer;
  const preset = graphicsPresetOf(preferences, renderer);
  const shake = cameraShakePercent(preferences, prefersReducedMotion());
  const fov = fieldOfViewDegrees(preferences);
  return (
    <div className="settings-stack">
      <Group title="Quality">
        <Row label="Preset">
          <select
            value={preset}
            onChange={(e) => {
              if (e.target.value === "custom") return;
              updateGraphics(presetGraphics(e.target.value as GraphicsPreset, renderer));
            }}
          >
            {(["low", "medium", "high", "ultra"] as const).map((value) => (
              <option key={value} value={value}>
                {presetLabels[value]}
              </option>
            ))}
            {preset === "custom" && <option value="custom">{presetLabels.custom}</option>}
          </select>
        </Row>
        <Row
          label="Anti-aliasing"
          hint={renderer === "webgl2" ? "TAA is not available in this browser." : undefined}
        >
          <select
            value={preferences.antialiasing}
            onChange={(e) =>
              updateGraphics({
                antialiasing: e.target.value as GraphicsPreferences["antialiasing"],
              })
            }
          >
            {antialiasingOptions.map(({ value, label }) => (
              <option key={value} value={value} disabled={!supportsAntialiasing(value, renderer)}>
                {label}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Shadows">
          <select
            value={preferences.shadows}
            onChange={(e) => updateGraphics({ shadows: e.target.value as ShadowQuality })}
          >
            {shadowOptions.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </Row>
      </Group>
      <Group title="Effects">
        <Check
          label="Ambient occlusion"
          hint="Soft shade where surfaces meet."
          checked={preferences.ambientOcclusion}
          onChange={(ambientOcclusion) => updateGraphics({ ambientOcclusion })}
        />
        <Check
          label="Bloom"
          checked={preferences.bloom}
          onChange={(bloom) => updateGraphics({ bloom })}
        />
        <Row label="Weather" hint="Reduced shows less rain.">
          <select
            value={weatherOf(preferences, prefersReducedMotion())}
            onChange={(e) => updateGraphics({ weather: e.target.value as Weather })}
          >
            {weatherOptions.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Camera shake" value={`${shake}%`}>
          <input
            type="range"
            min={CAMERA_SHAKE.min}
            max={CAMERA_SHAKE.max}
            step={CAMERA_SHAKE.step}
            value={shake}
            aria-valuetext={`${shake} percent`}
            onChange={(e) => updateGraphics({ cameraShake: Number(e.target.value) })}
          />
        </Row>
        <Row label="Field of view" value={`${fov}°`}>
          <input
            type="range"
            min={FIELD_OF_VIEW.min}
            max={FIELD_OF_VIEW.max}
            step={FIELD_OF_VIEW.step}
            value={fov}
            aria-valuetext={`${fov} degrees`}
            onChange={(e) => updateGraphics({ fieldOfView: Number(e.target.value) })}
          />
        </Row>
      </Group>
      <div className="settings-actions">
        <button
          className="kit-button"
          type="button"
          onClick={() =>
            updateGraphics({
              ...defaultGraphics,
              cameraShake: undefined,
              fieldOfView: undefined,
              weather: undefined,
            })
          }
        >
          Reset graphics
        </button>
      </div>
      {error && <p role="status">{error}</p>}
    </div>
  );
}
