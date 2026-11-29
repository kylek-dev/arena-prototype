import { UI_SCALE } from "../../domain/preferences/schema";
import { updateConfig, useConfigSelector } from "../../state/config";
import { Fragment } from "react";
import type { BarTextStyle } from "../../domain/units/bar-text";
import {
  COOLDOWN_NUMBER_SECONDS,
  type CooldownNumbers,
} from "../../domain/abilities/cooldown-presentation";
import { ALERT_THRESHOLD, type Alert, type AlertPreferences } from "../../domain/units/alerts";
import { Check, Group, Row } from "./controls";

/** Settings → Interface → General: what the whole interface shows. Saved
 * with the interface profile. */
export function InterfaceSettings() {
  const uiScale = useConfigSelector((c) => c.uiScale);
  const text = useConfigSelector((c) => c.barText);
  const alerts = useConfigSelector((c) => c.alerts);
  const numbers = useConfigSelector((c) => c.cooldownNumbers);
  const setNumbers = (next: Partial<CooldownNumbers>) =>
    updateConfig((c) => ({ ...c, cooldownNumbers: { ...c.cooldownNumbers, ...next } }));
  const setAlert = (which: keyof AlertPreferences, next: Partial<Alert>) =>
    updateConfig((c) => ({
      ...c,
      alerts: { ...c.alerts, [which]: { ...c.alerts[which], ...next } },
    }));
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
      <Group
        title="Alerts"
        description="A frame pulses while its unit runs low: the health bar and nameplate in ember, the resource bar in blue."
      >
        {(
          [
            ["lowHealth", "Low health alert", "Low health below"],
            ["lowResource", "Low resource alert", "Low resource below"],
          ] as const
        ).map(([which, name, below]) => (
          <Fragment key={which}>
            <Check
              label={name}
              checked={alerts[which].enabled}
              onChange={(enabled) => setAlert(which, { enabled })}
            />
            <Row label={below} value={`${alerts[which].threshold}%`}>
              <input
                type="range"
                min={ALERT_THRESHOLD.min}
                max={ALERT_THRESHOLD.max}
                step={ALERT_THRESHOLD.step}
                disabled={!alerts[which].enabled}
                value={alerts[which].threshold}
                aria-valuetext={`${alerts[which].threshold} percent`}
                onChange={(e) => setAlert(which, { threshold: Number(e.target.value) })}
              />
            </Row>
          </Fragment>
        ))}
      </Group>
      <Group title="Cooldowns">
        <Check
          label="Show cooldown numbers"
          hint="The seconds left, over each action button's cooldown sweep."
          checked={numbers.enabled}
          onChange={(enabled) => setNumbers({ enabled })}
        />
        <Row
          label="Only for cooldowns longer than"
          hint="Judged by each cooldown's full length, not the time left: shorter ones show the sweep alone. 0 numbers every cooldown."
          value={`${numbers.minSeconds} s`}
        >
          <input
            type="range"
            min={COOLDOWN_NUMBER_SECONDS.min}
            max={COOLDOWN_NUMBER_SECONDS.max}
            step={COOLDOWN_NUMBER_SECONDS.step}
            disabled={!numbers.enabled}
            value={numbers.minSeconds}
            aria-valuetext={`${numbers.minSeconds} seconds`}
            onChange={(e) => setNumbers({ minSeconds: Number(e.target.value) })}
          />
        </Row>
      </Group>
    </div>
  );
}
