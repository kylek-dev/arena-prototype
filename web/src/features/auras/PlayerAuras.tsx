import { type Aura, buffsAndDebuffs } from "../../domain/units/auras";
import { updateConfig, useConfigSelector } from "../../state/config";
import { engine, interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { Placed } from "../../ui/Placed";
import { cancelOwnBuff } from "../../runtime/commands";
import { AuraRow, SAMPLE_AURAS } from "./AuraIcons";

const NONE: readonly Aura[] = [];

/** Icons in one row of a player section before it wraps. */
export const PLAYER_AURAS_PER_ROW = 8;

/**
 * The player's buffs and debuffs as two movable frames (ADR 0064; default:
 * the top-right corner, buffs above debuffs, growing from the right).
 * Each shows only while it has something, and a sample while the layout is
 * edited so it can be placed. A right-click on one of the buffs cancels it
 * (ADR 0146); the debuffs take no right-click.
 */
export function PlayerAuras() {
  const auras = useStore(engine, (s) => (s && !s.spectating ? (s.player.auras ?? NONE) : NONE));
  const tickRate = useStore(engine, (s) => s?.tickRate ?? 30);
  const editing = useStore(interaction, (s) => s.layout);
  const { buffs, debuffs } = buffsAndDebuffs(editing ? SAMPLE_AURAS : auras);
  return (
    <>
      <PlayerAuraSection
        id="playerBuffs"
        label="Your buffs"
        auras={buffs}
        tickRate={tickRate}
        editing={editing}
        onCancel={editing ? undefined : cancelOwnBuff}
      />
      <PlayerAuraSection
        id="playerDebuffs"
        label="Your debuffs"
        auras={debuffs}
        tickRate={tickRate}
        editing={editing}
      />
    </>
  );
}

function PlayerAuraSection({
  id,
  label,
  auras,
  tickRate,
  editing,
  onCancel,
}: {
  id: "playerBuffs" | "playerDebuffs";
  label: string;
  auras: readonly Aura[];
  tickRate: number;
  editing: boolean;
  onCancel?: (aura: Aura) => void;
}) {
  const value = useConfigSelector((c) => c.frames[id]);
  if (!auras.length) return null;
  return (
    <Placed
      id={id}
      value={value}
      onChange={(next) => updateConfig((c) => ({ ...c, frames: { ...c.frames, [id]: next } }))}
    >
      <AuraRow
        className="player-auras"
        auras={auras}
        tickRate={tickRate}
        perRow={PLAYER_AURAS_PER_ROW}
        align="end"
        label={label}
        tooltips={!editing}
        onCancel={onCancel}
      />
    </Placed>
  );
}
