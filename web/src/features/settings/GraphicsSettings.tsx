import { defaultGraphics, type GraphicsPreferences } from "../../domain/graphics";
import { graphics, graphicsSaveError, updateGraphics } from "../../state/graphics";
import { useStore } from "../../state/store";
import { Check, Group, Row } from "./controls";

export function GraphicsSettings() {
  const preferences = useStore(graphics, (v) => v);
  const error = useStore(graphicsSaveError, (v) => v);
  return (
    <div className="settings-stack">
      <Group title="Quality" description="Applies immediately. Saved on this device.">
        <Row
          label="Anti-aliasing"
          hint="Smooths floor lines and object outlines. Turn off for better performance."
        >
          <select
            value={preferences.antialiasing}
            onChange={(e) =>
              updateGraphics({
                antialiasing: e.target.value as GraphicsPreferences["antialiasing"],
              })
            }
          >
            <option value="off">Off · lower GPU cost</option>
            <option value="msaa4">4× MSAA · smoother edges (recommended)</option>
          </select>
        </Row>
        <Row
          label="Model detail"
          hint="Procedural characters only, not imported models. Rendering stays at native resolution."
        >
          <select
            value={preferences.modelDetail}
            onChange={(e) =>
              updateGraphics({ modelDetail: e.target.value as GraphicsPreferences["modelDetail"] })
            }
          >
            <option value="low">Low</option>
            <option value="high">High · rounder procedural characters</option>
          </select>
        </Row>
      </Group>
      <Group title="Effects">
        <Check
          label="Shadows"
          hint="Buildings, pillars and characters cast shadows. Turn off for better performance or a flatter, evenly lit arena."
          checked={preferences.shadows}
          onChange={(shadows) => updateGraphics({ shadows })}
        />
        <Check
          label="Weapon glow (bloom)"
          hint="Soft halos around bright energy. Off saves post-processing; the staff's own halo and sparks stay."
          checked={preferences.bloom}
          onChange={(bloom) => updateGraphics({ bloom })}
        />
      </Group>
      <div className="settings-actions">
        <button type="button" onClick={() => updateGraphics(defaultGraphics)}>
          Reset graphics
        </button>
      </div>
      {error && <p role="status">{error}</p>}
    </div>
  );
}
