import {
  type Antialiasing,
  CAMERA_SHAKE,
  FIELD_OF_VIEW,
  type GraphicsPreferences,
  type GraphicsPreset,
  type ShadowQuality,
  cameraShakePercent,
  defaultGraphics,
  fieldOfViewDegrees,
  graphicsPresetOf,
  presetGraphics,
  supportsAntialiasing,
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
  { value: "off", label: "Off · lowest GPU cost" },
  { value: "fxaa", label: "FXAA · cheap, slightly soft" },
  { value: "smaa", label: "SMAA · sharper than FXAA" },
  { value: "msaa4", label: "4× MSAA · crisp geometry edges (recommended)" },
  { value: "taa", label: "TAA · smoothest, a little soft in motion" },
];

const shadowOptions: { value: ShadowQuality; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "low", label: "Low · short range, hard edges" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High (recommended)" },
  { value: "ultra", label: "Ultra · sharpest, farthest" },
];

const presetLabels: Record<GraphicsPreset | "custom", string> = {
  low: "Low · fastest",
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
      <Group title="Quality" description="Applies immediately. Saved on this device.">
        <Row
          label="Preset"
          hint="Sets everything below at once. Change any of them to make your own mix."
        >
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
          hint={
            renderer === "webgl2"
              ? "Smooths jagged edges. TAA needs WebGPU; this browser is using WebGL2."
              : "Smooths jagged edges on floors, roofs and outlines. Off is fastest."
          }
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
        <Row
          label="Shadows"
          hint="Buildings, pillars and characters cast shadows. Lower settings reach less far and have softer detail; Off is fastest and lights everything evenly."
        >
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
        <Row
          label="Model detail"
          hint="Procedural characters only, not imported models. Rendering stays at native resolution."
        >
          <select
            value={preferences.modelDetail}
            onChange={(e) =>
              updateGraphics({
                modelDetail: e.target.value as GraphicsPreferences["modelDetail"],
              })
            }
          >
            <option value="low">Low</option>
            <option value="high">High · rounder procedural characters</option>
          </select>
        </Row>
      </Group>
      <Group title="Effects">
        <Check
          label="Ambient occlusion"
          hint="Soft shade in doorways, under eaves and where walls meet the ground, baked into the town's buildings. Off costs slightly less memory bandwidth."
          checked={preferences.ambientOcclusion}
          onChange={(ambientOcclusion) => updateGraphics({ ambientOcclusion })}
        />
        <Check
          label="Weapon glow (bloom)"
          hint="Soft halos around bright energy. Off saves post-processing; the staff's own halo and sparks stay."
          checked={preferences.bloom}
          onChange={(bloom) => updateGraphics({ bloom })}
        />
        <Row
          label="Camera shake"
          hint="The view trembles when a heavy spell lands near you. Aiming and targeting stay steady. Starts at 0% when your system asks for reduced motion."
          value={`${shake}%`}
        >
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
        <Row
          label="Field of view"
          hint="How wide the camera sees, in degrees across a 16:9 screen. Wider shows more around you; narrower makes everything bigger."
          value={`${fov}°`}
        >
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
            updateGraphics({ ...defaultGraphics, cameraShake: undefined, fieldOfView: undefined })
          }
        >
          Reset graphics
        </button>
      </div>
      {error && <p role="status">{error}</p>}
    </div>
  );
}
