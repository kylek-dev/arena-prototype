import { DR_ICON_SIZE, UI_SCALE } from "../../domain/preferences/schema";
import { FONTS, type Font } from "../../domain/fonts";
import { updateConfig, useConfigSelector } from "../../state/config";
import { Fragment } from "react";
import type { BarTextStyle } from "../../domain/units/bar-text";
import { type CooldownNumbers } from "../../domain/abilities/cooldown-presentation";
import { ALERT_THRESHOLD, type Alert, type AlertPreferences } from "../../domain/units/alerts";
import { Check, Group, Row } from "./controls";
import { togglePerformanceDisplay } from "../performance/PerformanceDisplay";
import type { ControlAlertPreferences } from "../../domain/units/auras";

/** Settings → Interface → General: what the whole interface shows. Saved
 * with the interface profile. */
export function InterfaceSettings() {
  const uiScale = useConfigSelector((c) => c.uiScale);
  const font = useConfigSelector((c) => c.font);
  const text = useConfigSelector((c) => c.barText);
  const arenaCastTarget = useConfigSelector((c) => c.arenaCastTarget);
  const drSize = useConfigSelector((c) => c.arenaDrSize);
  const alerts = useConfigSelector((c) => c.alerts);
  const control = useConfigSelector((c) => c.controlAlert);
  const numbers = useConfigSelector((c) => c.cooldownNumbers);
  const performance = useConfigSelector((c) => c.frames.performance.visible);
  const dispelColours = useConfigSelector((c) => c.auraDispelColours);
  const setNumbers = (next: Partial<CooldownNumbers>) =>
    updateConfig((c) => ({ ...c, cooldownNumbers: { ...c.cooldownNumbers, ...next } }));
  const setAlert = (which: keyof AlertPreferences, next: Partial<Alert>) =>
    updateConfig((c) => ({
      ...c,
      alerts: { ...c.alerts, [which]: { ...c.alerts[which], ...next } },
    }));
  return (
    <div className="settings-stack">
      <Group title="Size and font">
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
        <Row label="Font" hint="Titles, then all other text. Inter is the plainest to read.">
          <select
            className="font-choice"
            value={font}
            onChange={(e) => updateConfig((c) => ({ ...c, font: e.target.value as Font }))}
          >
            {FONTS.map(({ id, label }) => (
              <option key={id} value={id} data-font={id}>
                {label}
              </option>
            ))}
          </select>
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
        <Check
          label="Show who arena enemies are casting at"
          hint="An arena frame's cast bar, beside the frame, names the cast's target: you, a teammate or another enemy."
          checked={arenaCastTarget}
          onChange={(on) => updateConfig((c) => ({ ...c, arenaCastTarget: on }))}
        />
        <Row label="Diminishing returns icon size" value={`${drSize} px`}>
          <input
            type="range"
            aria-label="Diminishing returns icon size"
            min={DR_ICON_SIZE.min}
            max={DR_ICON_SIZE.max}
            step={1}
            value={drSize}
            onChange={(e) => updateConfig((c) => ({ ...c, arenaDrSize: +e.target.value }))}
          />
        </Row>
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
        <Check
          label="Crowd control alert"
          hint="When you are stunned, silenced, rooted and the like: what holds you and for how long, in the middle of the screen (move it in Edit layout)."
          checked={control.enabled}
          onChange={(enabled) =>
            updateConfig((c) => ({ ...c, controlAlert: { ...c.controlAlert, enabled } }))
          }
        />
        <Row label="Alert for">
          <select
            disabled={!control.enabled}
            value={control.scope}
            onChange={(e) =>
              updateConfig((c) => ({
                ...c,
                controlAlert: {
                  ...c.controlAlert,
                  scope: e.target.value as ControlAlertPreferences["scope"],
                },
              }))
            }
          >
            <option value="all">Any crowd control</option>
            <option value="lossOfControl">Losing control · stun, incapacitate, fear</option>
          </select>
        </Row>
      </Group>
      <Group title="Buffs and debuffs">
        <Check
          label="Colour buffs and debuffs by dispel type"
          hint="A debuff's edge shows its dispel type: Magic blue, Poison green, Curse violet, Bleed red, grey when nothing removes it. An enemy's buff is edged blue when you can purge it. Tooltips name the type either way."
          checked={dispelColours}
          onChange={(on) => updateConfig((c) => ({ ...c, auraDispelColours: on }))}
        />
      </Group>
      <Group title="Cooldowns">
        <Check
          label="Show cooldown numbers"
          hint="The seconds left, over each action button's cooldown sweep."
          checked={numbers.enabled}
          onChange={(enabled) => setNumbers({ enabled })}
        />
      </Group>
      <Group title="Performance">
        <Check
          label="Show FPS and latency"
          hint="Frames a second and the round trip to the server, coloured green, gold or red. Also /fps; move it in Edit layout."
          checked={performance}
          onChange={(show) => togglePerformanceDisplay(show)}
        />
      </Group>
    </div>
  );
}
