import { type CSSProperties, memo, useMemo } from "react";
import { auraIconAt, SPELLS } from "../../domain/abilities/catalog";
import { ownKit } from "../../domain/classes";
import {
  type Aura,
  auraGroups,
  auraSeconds,
  auraSpent,
  auraStage,
  controlLabel,
  type DispelView,
  dispelView,
  formatAuraTime,
  inRenewWindow,
  purgeTypes,
  stageNumber,
} from "../../domain/units/auras";
import { useConfigSelector } from "../../state/config";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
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
      return aura.debuff ? "Slowed" : "Faster";
    case "shield":
      return aura.amount ? `Absorbs ${formatAmount(aura.amount)}` : "Shield";
    // ADR 0104.
    case "immunity":
      return "Immune";
    case "parry":
      return "Parrying";
    // ADR 0112.
    case "stealth":
      return "Stealthed";
    // ADR 0113.
    case "link":
      return "Linked";
    default:
      return "Active";
  }
}

function timeLeft(seconds: number) {
  const text = formatAuraTime(seconds);
  return text.endsWith("m") ? text : `${text} s`;
}

/** What a spell does to the unit, all its parts in one line: each thing
 * once, with its own time where that is not the icon's. "Active" says
 * nothing beside another effect, so it stands only alone. */
export function auraEffects(aura: Aura, also: readonly Aura[], tickRate: number): string {
  if (!also.length) return auraEffectLabel(aura);
  const shown = timeLeft(auraSeconds(aura, tickRate));
  const words = [aura, ...also].map((part) => {
    const label = auraEffectLabel(part);
    const left = timeLeft(auraSeconds(part, tickRate));
    const same = part === aura || label === "Active" || (!aura.untimed && left === shown);
    return same || part.untimed ? label : `${label} (${left})`;
  });
  const telling = [...new Set(words)].filter((word) => word !== "Active");
  return telling.length ? telling.join(", ") : "Active";
}

type AuraIconProps = {
  aura: Aura;
  /** The same spell's other parts, told in the tooltip (`auraGroups`). */
  also?: readonly Aura[];
  tickRate: number;
  showTime?: boolean;
  /** Off for layout samples: the editor shows no tooltips. */
  tooltip?: boolean;
  /** What it shows of its dispel type (`dispelView`). */
  dispel?: DispelView;
  /** It lights up in its last seconds, when renewing it is rewarded
   * (`inRenewWindow`): the player's own effects. */
  renewable?: boolean;
  /** A right-click cancels it (the player's own buffs, ADR 0146). */
  onCancel?: (aura: Aura) => void;
};

const NO_PARTS: readonly Aura[] = [];

/** Whether an icon is lit. */
const isLit = ({ aura, also = NO_PARTS, tickRate, renewable }: AuraIconProps) =>
  !!renewable && [aura, ...also].some((part) => inRenewWindow(part, tickRate));

/** Whether an icon would look, read and act the same for both (ADR 0204):
 * a state arrives many times a second, and an aura with 15 s left shows
 * another number once a second. */
export function sameIcon(a: AuraIconProps, b: AuraIconProps): boolean {
  const { aura: was, dispel: before = {} } = a;
  const { aura: is, dispel: after = {} } = b;
  const stage = auraStage(was, a.also);
  const next = auraStage(is, b.also);
  return (
    was.spell === is.spell &&
    was.kind === is.kind &&
    was.control === is.control &&
    was.debuff === is.debuff &&
    was.caster === is.caster &&
    was.amount === is.amount &&
    was.untimed === is.untimed &&
    stage.level === next.level &&
    stage.count === next.count &&
    isLit(a) === isLit(b) &&
    auraEffects(was, a.also ?? NO_PARTS, a.tickRate) ===
      auraEffects(is, b.also ?? NO_PARTS, b.tickRate) &&
    auraSpent(was) === auraSpent(is) &&
    formatAuraTime(auraSeconds(was, a.tickRate)) === formatAuraTime(auraSeconds(is, b.tickRate)) &&
    before.label === after.label &&
    before.edge === after.edge &&
    before.type === after.type &&
    a.showTime === b.showTime &&
    a.tooltip === b.tooltip &&
    a.onCancel === b.onCancel
  );
}

/**
 * One spell's buff or debuff (ADR 0064), however many things it does: the
 * spell's icon (or symbol) in a square
 * stone edge lined jade for a buff, ember for a debuff and arcane for crowd
 * control, a shade sweeping down as its time runs out, and the time left
 * under it (never over the icon). With the dispel colours option (ADR
 * 0105) the line takes the dispel type's colour instead (`dispel.edge`).
 * An aura with stages shows its stage's own picture, and its count (or
 * stage) in the corner. An own effect lights up in its last seconds
 * (`renewable`).
 * Hovering it shows the spell, what it does, its dispel type (`dispel.label`,
 * in the type's colour) and the time left; it never takes the keyboard from
 * the game.
 */
export const AuraIcon = memo(function AuraIcon({
  aura,
  also = NO_PARTS,
  tickRate,
  showTime = true,
  tooltip = true,
  dispel = {},
  renewable = false,
  onCancel,
}: AuraIconProps) {
  const meta = SPELLS[aura.spell];
  const stage = auraStage(aura, also);
  const number = stageNumber(stage);
  const look = { symbol: meta.symbol, icon: auraIconAt(meta, stage.level) };
  const seconds = auraSeconds(aura, tickRate);
  const effect = auraEffects(aura, also, tickRate);
  // A link lasting until broken (ADR 0113) shows no clock and no sweep.
  const untimed = aura.untimed === true;
  const left = untimed ? (aura.kind === "link" ? "Until broken" : "Active") : timeLeft(seconds);
  const style = { "--aura-spent": `${auraSpent(aura)}%` } as CSSProperties;
  const icon = (
    <span
      className="aura-icon"
      data-polarity={aura.debuff ? "debuff" : "buff"}
      data-control={aura.control ?? undefined}
      data-dispel={dispel.edge}
      data-renew={isLit({ aura, also, tickRate, renewable }) ? "true" : undefined}
      style={style}
      role="img"
      aria-label={`${meta.name}, ${aura.debuff ? "debuff" : "buff"}: ${effect}, ${
        dispel.label ? `${dispel.label}, ` : ""
      }${stage.level === undefined ? "" : `level ${stage.level}, `}${
        stage.count === undefined ? "" : `count ${stage.count}, `
      }${untimed ? left.toLowerCase() : `${left} left`}`}
      data-cancellable={onCancel ? "true" : undefined}
      onContextMenu={
        onCancel
          ? (event) => {
              event.preventDefault();
              // A link stays, and asks for nothing: another part goes.
              onCancel(also.find((part) => aura.kind === "link" && part.kind !== "link") ?? aura);
            }
          : undefined
      }
    >
      <span className="aura-face">
        <SpellIcon spell={look} />
        {number !== null && <span className="aura-count">{number}</span>}
      </span>
      {showTime && !untimed && <span className="aura-time">{formatAuraTime(seconds)}</span>}
    </span>
  );
  if (!tooltip) return icon;
  return (
    <Hint
      side="bottom"
      text={
        <TooltipCard
          title={meta.name}
          icon={<SpellIcon spell={look} />}
          description={meta.description}
          facts={[
            { label: aura.debuff ? "Debuff" : "Buff", value: effect },
            ...(dispel.label
              ? [
                  {
                    label: "Dispel",
                    value: (
                      <span className="dispel-type" data-dispel={dispel.type?.toLowerCase()}>
                        {dispel.label}
                      </span>
                    ),
                  },
                ]
              : []),
            ...(stage.level === undefined ? [] : [{ label: "Level", value: `${stage.level}` }]),
            ...(stage.count === undefined ? [] : [{ label: "Count", value: `${stage.count}` }]),
            { label: "Time left", value: left },
          ]}
          footer={onCancel ? "Right-click to cancel" : undefined}
        />
      }
    >
      {icon}
    </Hint>
  );
}, sameIcon);

/** The part that says how a spell's icon is dispelled: one that can be, if
 * any, or the healer would pass over it. */
function dispelPart(aura: Aura, also: readonly Aura[]): Aura {
  return [aura, ...also].find((part) => part.dispel && part.dispel !== "None") ?? aura;
}

/** A row of buffs or debuffs, wrapping after `perRow` icons; `align` end
 * grows them from the right. `hostile`: the unit is an enemy, so its buffs
 * say whether the player can purge them (ADR 0105). */
export function AuraRow({
  auras,
  tickRate,
  perRow,
  align = "start",
  label,
  className = "",
  showTime,
  tooltips = true,
  hostile = false,
  renewOwn = false,
  onCancel,
}: {
  auras: readonly Aura[];
  tickRate: number;
  perRow: number;
  align?: "start" | "end";
  label: string;
  className?: string;
  showTime?: boolean;
  tooltips?: boolean;
  hostile?: boolean;
  /** The player's own effects light up in their last seconds. */
  renewOwn?: boolean;
  /** A right-click on an icon cancels it (the player's own buffs, ADR
   * 0146); absent, a right-click does nothing. */
  onCancel?: (aura: Aura) => void;
}) {
  const colours = useConfigSelector((c) => c.auraDispelColours);
  const playerClass = useStore(engine, (s) => s?.playerClass);
  const purges = useMemo(() => purgeTypes(ownKit({ playerClass })), [playerClass]);
  return (
    <div
      className={`aura-row ${className}`}
      data-align={align}
      style={{ "--aura-per-row": perRow } as CSSProperties}
      role="group"
      aria-label={label}
    >
      {auraGroups(auras).map(({ key, aura, also }) => (
        <AuraIcon
          key={key}
          aura={aura}
          also={also}
          tickRate={tickRate}
          showTime={showTime}
          tooltip={tooltips}
          dispel={dispelView(dispelPart(aura, also), { colours, hostile, purges })}
          renewable={renewOwn && aura.caster === "Player"}
          onCancel={onCancel && !SPELLS[aura.spell]?.noCancel ? onCancel : undefined}
        />
      ))}
    </div>
  );
}

/** Buffs and debuffs the layout editor shows so the sections can be placed:
 * one debuff of each dispel type (ADR 0105), crowd control among them. */
export const SAMPLE_AURAS: readonly Aura[] = [
  {
    spell: "quicken",
    kind: "movement",
    control: null,
    debuff: false,
    remainingTicks: 120,
    durationTicks: 180,
    caster: "Player",
    dispel: "Magic",
  },
  {
    spell: "fervor",
    kind: "modifier",
    control: null,
    debuff: false,
    remainingTicks: 200,
    durationTicks: 300,
    caster: "Player",
    dispel: "Magic",
  },
  {
    spell: "wellspring",
    kind: "healOverTime",
    control: null,
    debuff: false,
    remainingTicks: 60,
    durationTicks: 180,
    caster: "Team1",
    dispel: "Magic",
  },
  {
    spell: "clout",
    kind: "control",
    control: "stun",
    debuff: true,
    remainingTicks: 40,
    durationTicks: 60,
    caster: "Opponent1",
    dispel: "None",
  },
  {
    spell: "blight",
    kind: "damageOverTime",
    control: null,
    debuff: true,
    remainingTicks: 150,
    durationTicks: 180,
    caster: "Opponent1",
    dispel: "Poison",
  },
  {
    spell: "slumber",
    kind: "control",
    control: "incapacitate",
    debuff: true,
    remainingTicks: 90,
    durationTicks: 180,
    caster: "Opponent2",
    dispel: "Magic",
  },
  {
    spell: "mark_of_ruin",
    kind: "modifier",
    control: null,
    debuff: true,
    remainingTicks: 120,
    durationTicks: 240,
    caster: "Opponent2",
    dispel: "Curse",
  },
  {
    spell: "test_gash",
    kind: "damageOverTime",
    control: null,
    debuff: true,
    remainingTicks: 100,
    durationTicks: 180,
    caster: "Opponent1",
    dispel: "Bleed",
  },
];
