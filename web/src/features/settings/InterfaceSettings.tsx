import { UI_SCALE } from "../../domain/preferences/schema";
import { updateConfig, useConfigSelector } from "../../state/config";
import { Group, Row } from "./controls";

/** Settings → Interface → General: what the whole interface shows. Saved
 * with the interface profile. */
export function InterfaceSettings() {
  const uiScale = useConfigSelector((c) => c.uiScale);
  return (
    <div className="settings-stack">
      <Group title="Size">
        <Row
          label="Interface scale"
          hint="Every frame, bar, nameplate and window grows or shrinks with it."
          value={`${Math.round(uiScale * 100)}%`}
        >
          <input
            type="range"
            min={UI_SCALE.min}
            max={UI_SCALE.max}
            step={UI_SCALE.step}
            value={uiScale}
            onChange={(e) => updateConfig((c) => ({ ...c, uiScale: +e.target.value }))}
          />
        </Row>
      </Group>
    </div>
  );
}
