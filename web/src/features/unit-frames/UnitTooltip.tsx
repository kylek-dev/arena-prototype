import { unitClassName } from "../../domain/classes";
import { resolveUnit } from "../../domain/units/tags";
import { barText } from "../../domain/units/bar-text";
import { titledName } from "../../domain/cosmetics";
import { absorbTotal } from "../../domain/units/auras";
import { formatAmount } from "../../domain/numbers";
import type { Entity } from "../../domain/units/selection";
import { unitRoster } from "../../runtime/commands";
import { hoveredFrame } from "../../runtime/unit-hover";
import { updateConfig, useConfigSelector } from "../../state/config";
import { draggingSpell, engine, error, focus, interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { Placed } from "../../ui/Placed";
import { TooltipCard } from "../../ui/Tooltip";
import { DEFAULT_HEALTH } from "../../generated/spells.js";

export function UnitTooltip() {
  const state = useStore(engine, (s) => s);
  const focused = useStore(focus, (s) => s);
  const tag = useStore(hoveredFrame, (s) => s);
  const mode = useStore(interaction, (s) => s);
  const dragging = useStore(draggingSpell, (s) => s);
  const failed = useStore(error, (s) => s);
  const value = useConfigSelector((c) => c.frames.unitTooltip);
  const textStyle = useConfigSelector((c) => c.barText.style);
  const activeTag = tag ?? state?.hoveredUnit;
  const unit: Entity | null = mode.layout
    ? {
        id: "sample-tooltip",
        name: "Enemy Bot",
        health: Math.round(DEFAULT_HEALTH * 0.75),
        maxHealth: DEFAULT_HEALTH,
      }
    : state && activeTag
      ? resolveUnit(activeTag, unitRoster(state, focused))
      : null;
  const suppressed =
    dragging ||
    mode.quick ||
    !!mode.capture ||
    mode.panel === "menu" ||
    mode.panel === "settings" ||
    !!failed;
  if (!mode.layout && (!unit || suppressed)) return null;
  if (!unit) return null;
  const className = unitClassName(unit.classId);
  return (
    <Placed
      id="unitTooltip"
      value={value}
      onChange={(next) =>
        updateConfig((c) => ({ ...c, frames: { ...c.frames, unitTooltip: next } }))
      }
    >
      <div
        className={`tooltip unit-tooltip ${mode.layout ? "" : "unit-tooltip-live"}`}
        role={mode.layout ? undefined : "tooltip"}
        id="unit-tooltip"
      >
        <TooltipCard
          // The name with its title (ADR 0151), and the account's full
          // handle: display names are not unique, the handle is.
          title={titledName(unit.name, unit.title)}
          facts={[
            ...(unit.handle && unit.handle !== unit.name
              ? [{ label: "Player", value: unit.handle }]
              : []),
            // What the unit plays, when the engine names its class.
            ...(className ? [{ label: "Class", value: className }] : []),
            { label: "Health", value: barText(unit.health, unit.maxHealth, textStyle) },
            // What its shields absorb before health (ADR 0103), if any.
            ...(absorbTotal(unit.auras) > 0
              ? [{ label: "Absorb", value: formatAmount(absorbTotal(unit.auras)) }]
              : []),
            // Every resource of the unit's class (ADR 0094), else its one
            // resource, else nothing to show.
            ...(unit.resources?.length
              ? unit.resources.map((r) => ({
                  label: r.id,
                  value: barText(r.value, r.max, textStyle),
                }))
              : typeof unit.resource === "number" && typeof unit.maxResource === "number"
                ? [
                    {
                      label: "Resource",
                      value: barText(unit.resource, unit.maxResource, textStyle),
                    },
                  ]
                : []),
          ]}
          status={unit.health === 0 ? "Defeated" : undefined}
          footer={mode.layout ? "Unit tooltip · layout preview" : undefined}
        />
      </div>
    </Placed>
  );
}
