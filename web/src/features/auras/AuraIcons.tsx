import type { CSSProperties } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import {
  type Aura,
  auraFraction,
  auraKey,
  auraSeconds,
  controlLabel,
  formatAuraTime,
} from "../../domain/units/auras";
import { formatAmount } from "../../domain/numbers";
import { Hint, TooltipCard } from "../../ui/Tooltip";
import { SpellIcon } from "../abilities/SpellIcon";
import "./auras.css";

/** What an aura does, in a word or two. */
export function auraEffectLabel(aura: Aura): string {
  if (aura.control) return controlLabel(aura.control);
  switch (aura.kind) {
    case "damageOverTime":
      return "Damage over time";
    case "healOverTime":
      return "Healing over time";
    case "movement":
      return aura.debuff ? "Slowed" : "Quickened";
    case "shield":
      return aura.amount ? `Absorbs ${formatAmount(aura.amount)}` : "Shield";
    // ADR 0104.
    case "immunity":
      return "Immune";
    case "parry":
      return "Parrying";
    default:
      return "Modifier";
  }
}

function timeLeft(seconds: number) {
  const text = formatAuraTime(seconds);
  return text.endsWith("m") ? text : `${text} s`;
}

/**
 * One buff or debuff (ADR 0064): the spell's icon (or symbol) in a square
 * stone edge lined jade for a buff, ember for a debuff and arcane for crowd
 * control, a shade sweeping down as its time runs out, and the time left
 * under it (never over the icon).
 * Hovering it shows the spell, what it does and the time left; it never
 * takes the keyboard from the game.
 */
export function AuraIcon({
  aura,
  tickRate,
  showTime = true,
  tooltip = true,
}: {
  aura: Aura;
  tickRate: number;
  showTime?: boolean;
  /** Off for layout samples: the editor shows no tooltips. */
  tooltip?: boolean;
}) {
  const meta = SPELLS[aura.spell];
  const seconds = auraSeconds(aura, tickRate);
  const effect = auraEffectLabel(aura);
  const style = { "--aura-spent": `${(1 - auraFraction(aura)) * 100}%` } as CSSProperties;
  const icon = (
    <span
      className="aura-icon"
      data-polarity={aura.debuff ? "debuff" : "buff"}
      data-control={aura.control ?? undefined}
      style={style}
      role="img"
      aria-label={`${meta.name}, ${aura.debuff ? "debuff" : "buff"}: ${effect}, ${timeLeft(seconds)} left`}
    >
      <span className="aura-face">
        <SpellIcon spell={meta} />
      </span>
      {showTime && <span className="aura-time">{formatAuraTime(seconds)}</span>}
    </span>
  );
  if (!tooltip) return icon;
  return (
    <Hint
      side="bottom"
      text={
        <TooltipCard
          title={meta.name}
          description={meta.description}
          facts={[
            { label: aura.debuff ? "Debuff" : "Buff", value: effect },
            { label: "Time left", value: timeLeft(seconds) },
          ]}
        />
      }
    >
      {icon}
    </Hint>
  );
}

/** A row of buffs or debuffs, wrapping after `perRow` icons; `align` end
 * grows them from the right. */
export function AuraRow({
  auras,
  tickRate,
  perRow,
  align = "start",
  label,
  className = "",
  showTime,
  tooltips = true,
}: {
  auras: readonly Aura[];
  tickRate: number;
  perRow: number;
  align?: "start" | "end";
  label: string;
  className?: string;
  showTime?: boolean;
  tooltips?: boolean;
}) {
  return (
    <div
      className={`aura-row ${className}`}
      data-align={align}
      style={{ "--aura-per-row": perRow } as CSSProperties}
      role="group"
      aria-label={label}
    >
      {auras.map((aura) => (
        <AuraIcon
          key={auraKey(aura)}
          aura={aura}
          tickRate={tickRate}
          showTime={showTime}
          tooltip={tooltips}
        />
      ))}
    </div>
  );
}

/** Buffs and debuffs the layout editor shows so the sections can be placed. */
export const SAMPLE_AURAS: readonly Aura[] = [
  {
    spell: "quicken",
    kind: "movement",
    control: null,
    debuff: false,
    remainingTicks: 120,
    durationTicks: 180,
    caster: "Player",
  },
  {
    spell: "fervor",
    kind: "modifier",
    control: null,
    debuff: false,
    remainingTicks: 200,
    durationTicks: 300,
    caster: "Player",
  },
  {
    spell: "wellspring",
    kind: "healOverTime",
    control: null,
    debuff: false,
    remainingTicks: 60,
    durationTicks: 180,
    caster: "Team1",
  },
  {
    spell: "clout",
    kind: "control",
    control: "stun",
    debuff: true,
    remainingTicks: 40,
    durationTicks: 60,
    caster: "Opponent1",
  },
  {
    spell: "blight",
    kind: "damageOverTime",
    control: null,
    debuff: true,
    remainingTicks: 150,
    durationTicks: 180,
    caster: "Opponent1",
  },
  {
    spell: "hobble",
    kind: "movement",
    control: null,
    debuff: true,
    remainingTicks: 90,
    durationTicks: 180,
    caster: "Opponent2",
  },
];
