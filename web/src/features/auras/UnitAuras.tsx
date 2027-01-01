import { type Aura, buffsAndDebuffs } from "../../domain/units/auras";
import type { Entity } from "../../domain/units/selection";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { FramePart, useIconAlign, useSplitAuras } from "../unit-frames/FramePart";
import { AuraRow, SAMPLE_AURAS } from "./AuraIcons";

/** Frames that carry buff and debuff rows (the player has its own sections). */
export type AuraFrameRole = "target" | "focus" | "teammate" | "opponent";

const LARGE = new Set<AuraFrameRole>(["target", "focus"]);

/** Whether a frame of `role` carries buff and debuff rows. */
export function isAuraFrameRole(role: string): role is AuraFrameRole {
  return role === "target" || role === "focus" || role === "teammate" || role === "opponent";
}
const NONE: readonly Aura[] = [];

/**
 * A unit frame's buffs and debuffs (ADR 0064): debuffs first (crowd
 * control leading), then buffs. Outside the frame's box, so they never
 * change its size or move it: under the cast bar's room on target and focus
 * frames, beside the frame (toward the screen's middle) in the party and
 * enemy lists. Each row is a part the player can place (ADR 0202); until
 * then the buffs follow the debuffs. Target and focus frames show
 * larger icons with their time; party and enemy frames smaller ones with
 * only the sweep. The layout editor shows samples.
 */
export function UnitAuras({
  role,
  unit,
  editing,
}: {
  role: AuraFrameRole;
  unit: Entity | null;
  editing: boolean;
}) {
  const tickRate = useStore(engine, (s) => s?.tickRate ?? 30);
  // An enemy's buffs say whether the player can purge them (ADR 0105).
  const hostile = useStore(engine, (s) => {
    if (role === "opponent") return true;
    if (role === "teammate" || !unit) return false;
    if (s?.roster) return s.roster.some((e) => e.id === unit.id && e.tag.startsWith("Opponent"));
    // Practice: everyone but the player is the enemy.
    return !!s && unit.id !== s.player.id;
  });
  // The player's own effects on the target and the focus light up when it is
  // time to renew them; a spectator has none.
  const renewOwn = useStore(engine, (s) => LARGE.has(role) && !editing && !s?.spectating);
  const split = useSplitAuras();
  const side = role === "opponent" ? "end" : "start";
  const align = { debuffs: useIconAlign("debuffs", side), buffs: useIconAlign("buffs", side) };
  const large = LARGE.has(role);
  const source = editing
    ? large
      ? SAMPLE_AURAS
      : SAMPLE_AURAS.slice(2, 5)
    : (unit?.auras ?? NONE);
  const { buffs, debuffs } = buffsAndDebuffs(source);
  if (!buffs.length && !debuffs.length) return null;
  const name = unit?.name ?? role;
  const perRow = large ? 10 : 8;
  return (
    <div className={`unit-auras ${role} ${large ? "large" : "small"}${split ? " split" : ""}`}>
      {debuffs.length > 0 && (
        <FramePart part="debuffs">
          <AuraRow
            auras={debuffs}
            tickRate={tickRate}
            perRow={perRow}
            align={align.debuffs}
            label={`${name} debuffs`}
            showTime={large}
            tooltips={!editing}
            hostile={hostile}
            renewOwn={renewOwn}
          />
        </FramePart>
      )}
      {buffs.length > 0 && (
        <FramePart part="buffs">
          <AuraRow
            auras={buffs}
            tickRate={tickRate}
            perRow={perRow}
            align={align.buffs}
            label={`${name} buffs`}
            showTime={large}
            tooltips={!editing}
            hostile={hostile}
            renewOwn={renewOwn}
          />
        </FramePart>
      )}
    </div>
  );
}
