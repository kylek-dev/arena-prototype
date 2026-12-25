import { useConfigSelector, updateConfig } from "../../state/config";
import { engine, focus, interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { interactUnit, unitRoster } from "../../runtime/commands";
import { resolveUnit, type UnitTag } from "../../domain/units/tags";
import type { Entity } from "../../domain/units/selection";
import { type CSSProperties, useEffect, useMemo, type ComponentProps } from "react";
import { Placed } from "../../ui/Placed";
import { controlLabel, priorityControl } from "../../domain/units/auras";
import { isAuraFrameRole, UnitAuras } from "../auras/UnitAuras";
import { UnitFrame } from "./UnitFrame";
import { showsCombat } from "./CombatMark";
import { PetFrames, PetSample } from "./PetFrames";
import { PartsOf } from "./FramePart";
import { SAMPLE_CAST } from "../cast-bar/PlayerCastBar";
import { hoveredFrame } from "../../runtime/unit-hover";
import { IDLE_QUEUE } from "../../domain/matchmaking";
import { matchQueue } from "../../state/network";
import { createStore } from "../../state/store";
import { openUnitMenu } from "../../state/unit-menu";
import { DEFAULT_HEALTH, DEFAULT_RESOURCES } from "../../generated/spells.js";

const NO_QUEUE = createStore(IDLE_QUEUE);
/** Layout previews show the arena class's pools from the combat data (ADR
 * 0094): health at three quarters, the first resource full. */
const SAMPLE_MAX_RESOURCE = DEFAULT_RESOURCES[0]?.max ?? 0;
/** Every resource of the arena class, the first full and the others half
 * (ADR 0094), so every role's preview shows a second resource's trough
 * when the class has one. */
const SAMPLE_RESOURCES = DEFAULT_RESOURCES.map((kind, index) => ({
  id: kind.id,
  value: index === 0 ? kind.max : Math.round(kind.max / 2),
  max: kind.max,
}));
const SAMPLE_RESOURCE = {
  resource: SAMPLE_MAX_RESOURCE,
  maxResource: SAMPLE_MAX_RESOURCE,
  resources: SAMPLE_RESOURCES,
};
const NONE: readonly (string | null)[] = [];

function TaggedFrame({
  tag,
  role,
  unit,
  editing,
  selected,
  showCast = true,
  portrait = true,
}: {
  tag: UnitTag;
  role: ComponentProps<typeof UnitFrame>["role"];
  unit: Entity | null;
  editing: boolean;
  selected: boolean;
  showCast?: boolean;
  portrait?: boolean;
}) {
  const hovered = useStore(hoveredFrame, (s) => s === tag);
  // The crowd control holding the unit, named on the button: what is inside
  // a button is not read out (ADR 0064).
  const control = unit?.disconnected ? null : priorityControl(unit?.auras)?.control;
  const heldBy = control ? controlLabel(control) : null;
  useEffect(
    () => () => {
      if (hoveredFrame.get() === tag) hoveredFrame.set(null);
    },
    [tag, unit?.id],
  );
  const auras = isAuraFrameRole(role) ? (
    <UnitAuras role={role} unit={unit} editing={editing} />
  ) : null;
  const frame = (
    <>
      <UnitFrame role={role} unit={unit} showCast={showCast} portrait={portrait} />
      {auras}
    </>
  );
  if (editing) return <div className="unit-entry-preview">{frame}</div>;
  return (
    <button
      type="button"
      className="unit-entry"
      data-unit-tag={tag}
      aria-describedby={hovered ? "unit-tooltip" : undefined}
      aria-pressed={selected}
      aria-label={`${
        tag.startsWith("Opponent")
          ? `Target ${unit?.name ?? tag}`
          : `Target ${tag}: ${unit?.name ?? "—"}`
      }${heldBy ? ` (${heldBy})` : ""}${showsCombat(unit) ? ", in combat" : ""}`}
      onMouseEnter={() => hoveredFrame.set(unit ? tag : null)}
      onMouseLeave={() => {
        if (hoveredFrame.get() === tag) hoveredFrame.set(null);
      }}
      onFocus={() => hoveredFrame.set(unit ? tag : null)}
      onBlur={() => {
        if (hoveredFrame.get() === tag) hoveredFrame.set(null);
      }}
      disabled={!unit}
      onClick={() => interactUnit(tag, "target")}
      onContextMenu={(e) => {
        e.preventDefault();
        // Arena (enemy) frames focus, Shift opening their menu (with their
        // class guide, ADR 0124); the others open the unit menu.
        // A right-click on the one already focused clears it.
        if (role === "opponent" && !e.shiftKey) {
          if (unit && focus.get() === unit.id) focus.set(null);
          else interactUnit(tag, "focus");
        } else
          openUnitMenu({
            tag,
            unitId: unit?.id ?? "",
            x: e.clientX,
            y: e.clientY,
            frame: role === "teammate" ? "team" : role === "opponent" ? "opponents" : role,
          });
      }}
    >
      {frame}
    </button>
  );
}

/** A party member who is not in this match: shown with the team, greyed,
 * and not a target. */
function PartyMate({ handle, portrait }: { handle: string | null; portrait: boolean }) {
  return (
    <section
      className={`unit-frame teammate party-away${portrait ? "" : " bare"}`}
      aria-label={`${handle ?? "Party member"} status`}
      // The same menu as the live frames (by handle: they have no unit here).
      onContextMenu={(e) => {
        e.preventDefault();
        if (handle)
          openUnitMenu({ kind: "party", handle, x: e.clientX, y: e.clientY, frame: "team" });
      }}
    >
      <div className="unit-heading">
        <span className="unit-name">
          <strong title={handle ?? undefined}>{handle ?? "Party member"}</strong>
        </span>
      </div>
      {portrait && <span className="unit-socket" />}
      {/* Empty bars fill the art's troughs; the words go across the health
          bar, on one line (the user's request of 2026-12-16). */}
      <div className="health-track">
        <span className="bar-value status" data-status="away">
          Not in this match
        </span>
      </div>
      <div className="resource-track" aria-hidden="true" />
    </section>
  );
}

/** Party members missing from the match on screen (all of them in practice). */
function usePartyAway(state: ReturnType<typeof engine.get>) {
  const queue = useStore(matchQueue, (q) => q);
  const mates = useStore(queue?.state ?? NO_QUEUE, (s) => s.party?.mates ?? NONE);
  const roster = state?.networked ? state.roster : undefined;
  return useMemo(() => {
    if (!mates.length) return NONE;
    const here = new Set(
      (roster ?? []).flatMap((unit) => (unit.handle ? [unit.handle.toLowerCase()] : [])),
    );
    return mates.filter((mate) => !mate || !here.has(mate.toLowerCase()));
  }, [mates, roster]);
}

/** A frame's unit tag: the unit's own when it has one (in a hub world the
 * frames are a filtered list, so the position is not the tag), else by
 * position (layout samples). */
function frameTag(unit: object, side: "team" | "opponents", index: number): UnitTag {
  const own = (unit as { tag?: unknown }).tag;
  return typeof own === "string"
    ? (own as UnitTag)
    : (`${side === "team" ? "Team" : "Opponent"}${index + 1}` as UnitTag);
}

export function Frames() {
  const state = useStore(engine, (s) => s),
    focused = useStore(focus, (s) => s),
    editing = useStore(interaction, (s) => s.layout);
  const frames = useConfigSelector((c) => c.frames);
  const castBarAttached = useConfigSelector((c) => c.castBarAttached);
  const selectedId = state ? unitRoster(state, focused).target?.id : null;
  const partyAway = usePartyAway(state);
  // In a hub world (ADR 0057) everyone is friendly: team frames show only
  // the party, and the training dummies take no frames of their own.
  const queue = useStore(matchQueue, (q) => q);
  const mates = useStore(queue?.state ?? NO_QUEUE, (s) => s.party?.mates ?? NONE);
  const inParty = (handle: string | undefined) =>
    !!handle && mates.some((mate) => mate?.toLowerCase() === handle.toLowerCase());
  return (
    <>
      {(["player", "target", "focus"] as const).map((role) => {
        const tag = { player: "Player", target: "Target", focus: "Focus" }[role] as UnitTag;
        const liveUnit = state ? resolveUnit(tag, unitRoster(state, focused)) : null;
        if (!editing && role !== "player" && !liveUnit) return null;
        // Layout samples: the player's own pool for the player frame, the
        // default class's for the sample enemy (each unit has its own class).
        const maximum =
          role === "player" ? (state?.player.maxHealth ?? DEFAULT_HEALTH) : DEFAULT_HEALTH;
        const unit = editing
          ? {
              id: `sample-${role}`,
              name: role === "player" ? "Player" : "Enemy Bot",
              health: Math.round(maximum * 0.75),
              maxHealth: maximum,
              ...SAMPLE_RESOURCE,
              // The player's own resources, where the engine reports them.
              ...(role === "player" && state?.player.resources
                ? {
                    resource: state.player.resources[0].value,
                    maxResource: state.player.resources[0].max,
                    resources: state.player.resources,
                    classId: state.player.classId,
                  }
                : {}),
              cast: SAMPLE_CAST,
              inCombat: true,
            }
          : liveUnit;
        return (
          <Placed
            key={role}
            id={role}
            parts
            value={frames[role]}
            onChange={(l) => updateConfig((c) => ({ ...c, frames: { ...c.frames, [role]: l } }))}
          >
            <PartsOf.Provider value={{ id: role, layout: frames[role], editing }}>
              <TaggedFrame
                tag={tag}
                role={role}
                unit={unit ?? null}
                editing={editing}
                selected={!!unit && unit.id === selectedId}
                showCast={role !== "player" || castBarAttached}
                portrait={frames[role].portrait !== false}
              />
              {/* The player's summons and companion (ADR 0111). */}
              {role === "player" && (editing ? <PetSample /> : <PetFrames />)}
            </PartsOf.Provider>
          </Placed>
        );
      })}
      {(["team", "opponents"] as const).map((side) => {
        const units = editing
          ? Array.from({ length: side === "team" ? 2 : 3 }, (_, index) => ({
              id: `sample-${side}-${index}`,
              name: side === "team" ? `Teammate ${index + 1}` : `Enemy Bot ${index + 1}`,
              health: Math.round(DEFAULT_HEALTH * 0.75),
              maxHealth: DEFAULT_HEALTH,
              ...SAMPLE_RESOURCE,
              cast: SAMPLE_CAST,
              inCombat: true,
            }))
          : state
            ? unitRoster(state, focused)[side].filter(
                (unit) =>
                  unit.id !== state.player.id &&
                  // In the hub the opponent frames would only list the
                  // training, tank and healing dummies: they are not shown
                  // (the user's request of 2026-12-21); a dummy targeted or
                  // focused keeps its target or focus frame.
                  (!state.hub || (side === "team" && inParty(unit.handle) && !unit.healingDummy)),
              )
            : [];
        const away = side === "team" && !editing ? partyAway : NONE;
        if (!editing && !units.length && !away.length) return null;
        return (
          <Placed
            key={side}
            id={side}
            parts
            value={frames[side]}
            onChange={(l) => updateConfig((c) => ({ ...c, frames: { ...c.frames, [side]: l } }))}
          >
            <PartsOf.Provider value={{ id: side, layout: frames[side], editing }}>
              <div
                className="opponent-list"
                style={
                  frames[side].gap === undefined
                    ? undefined
                    : ({ "--list-gap": `${frames[side].gap}px` } as CSSProperties)
                }
                role="group"
                aria-label={side === "team" ? "Team" : "Opponents"}
              >
                {units.map((unit, index) => (
                  <TaggedFrame
                    key={unit.id}
                    tag={frameTag(unit, side, index)}
                    role={side === "team" ? "teammate" : "opponent"}
                    unit={unit}
                    editing={editing}
                    selected={unit.id === selectedId}
                    portrait={frames[side].portrait !== false}
                  />
                ))}
                {away.map((mate, index) => (
                  <PartyMate
                    key={`party-${index}-${mate}`}
                    handle={mate}
                    portrait={frames[side].portrait !== false}
                  />
                ))}
              </div>
            </PartsOf.Provider>
          </Placed>
        );
      })}
    </>
  );
}
