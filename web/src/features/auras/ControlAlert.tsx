import type { CSSProperties } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import {
  type Aura,
  alertControl,
  auraFraction,
  auraSeconds,
  controlLabel,
  formatAuraTime,
  losesControl,
} from "../../domain/units/auras";
import { updateConfig, useConfigSelector } from "../../state/config";
import { engine, interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { Placed } from "../../ui/Placed";
import { SpellIcon } from "../abilities/SpellIcon";
import "./auras.css";

const NONE: readonly Aura[] = [];

/** The layout editor's sample: a stun part-way through. */
const SAMPLE: Aura = {
  spell: "clout",
  kind: "control",
  control: "stun",
  debuff: true,
  remainingTicks: 35,
  durationTicks: 60,
  caster: "Opponent1",
};

/**
 * The crowd control alert (ADR 0064): while crowd control holds the player,
 * a movable frame (default: centred a third of the way down) names it with
 * the spell's symbol, says for how long, and drains a bar. Losing control
 * (stun, incapacitate, fear) shows in arcane, the rest in ember. Off, or
 * limited to losing control, in Settings → Interface → General → Alerts.
 * Screen readers hear what holds the player once, not every tick.
 */
export function ControlAlert() {
  const auras = useStore(engine, (s) =>
    s && !s.spectating && s.player.health > 0 ? (s.player.auras ?? NONE) : NONE,
  );
  const tickRate = useStore(engine, (s) => s?.tickRate ?? 30);
  const editing = useStore(interaction, (s) => s.layout);
  const prefs = useConfigSelector((c) => c.controlAlert);
  const value = useConfigSelector((c) => c.frames.controlAlert);
  const live = alertControl(auras, prefs);
  const control = editing ? SAMPLE : live;
  // Always mounted, so a screen reader hears its text change (a region that
  // arrives already filled is often not read).
  const announcement = (
    <span className="control-alert-live" aria-live="assertive" aria-atomic="true">
      {live?.control ? `${controlLabel(live.control)} by ${SPELLS[live.spell].name}` : ""}
    </span>
  );
  if (!control?.control) return announcement;
  const label = controlLabel(control.control);
  const meta = SPELLS[control.spell];
  const lost = losesControl(control.control);
  return (
    <>
      {announcement}
      <Placed
        id="controlAlert"
        value={value}
        onChange={(next) =>
          updateConfig((c) => ({ ...c, frames: { ...c.frames, controlAlert: next } }))
        }
      >
        <div
          className="control-alert kit-plate"
          data-control={control.control}
          data-lost={lost ? "true" : undefined}
          style={{ "--alert-left": `${auraFraction(control) * 100}%` } as CSSProperties}
        >
          <span className="control-alert-icon" aria-hidden="true">
            <SpellIcon spell={meta} />
          </span>
          <span className="control-alert-text" aria-hidden="true">
            <strong>{label}</strong>
            <span className="control-alert-time">
              {formatAuraTime(auraSeconds(control, tickRate))}
            </span>
          </span>
          <span className="control-alert-bar" aria-hidden="true" />
        </div>
      </Placed>
    </>
  );
}
