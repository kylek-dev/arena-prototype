import { UI_SCALE } from "../../domain/preferences/schema";
import { updateConfig, useConfigSelector } from "../../state/config";
import type { BarTextStyle } from "../../domain/units/bar-text";
import { Check, Group, Row } from "./controls";

/** Settings → Interface → General: what the whole interface shows. Saved
 * with the interface profile. */
export function InterfaceSettings() {
  const uiScale = useConfigSelector((c) => c.uiScale);
  const text = useConfigSelector((c) => c.barText);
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
      <Group
        title="Unit frames"
        description="For every unit frame: yours, target, focus, party and enemies."
      >
        <Row label="Health and resource text" hint="The value written on the bars.">
          <select
            value={text.style}
            onChange={(e) =>
              updateConfig((c) => ({
                ...c,
                barText: { ...c.barText, style: e.target.value as BarTextStyle },
              }))
            }
          >
            <option value="actual">Actual · 3232/3232</option>
            <option value="percent">Percentage · 100%</option>
          </select>
        </Row>
        <Check
          label="Show the text only on mouseover"
          hint="Keeps the bars clean; pointing at a frame (or tabbing to it) shows its values."
          checked={text.show === "hover"}
          onChange={(hover) =>
            updateConfig((c) => ({
              ...c,
              barText: { ...c.barText, show: hover ? "hover" : "always" },
            }))
          }
        />
      </Group>
    </div>
  );
}
