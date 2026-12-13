import { type CSSProperties, useRef } from "react";
import { resourcePercent } from "../../domain/casting";
import { useFrameArt } from "./frame-art";
import { UnitCast } from "../cast-bar/UnitCast";
import { Spark, useHealthChanges } from "./health-effects";
import { isLowHealth, isLowResource } from "../../domain/units/alerts";
import type { Entity } from "../../domain/units/selection";
import type { FrameRole } from "../../domain/preferences/schema";
import { barText } from "../../domain/units/bar-text";
import { useConfigSelector } from "../../state/config";
import { SPELLS } from "../../domain/abilities/catalog";
import {
  absorbSegment,
  absorbTotal,
  auraSeconds,
  controlLabel,
  formatAuraTime,
  priorityControl,
} from "../../domain/units/auras";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { SpellIcon } from "../abilities/SpellIcon";
import "../auras/auras.css";

/** Frames drawn mirrored, the art's socket on the right: the units you face. */
const MIRRORED = new Set(["target", "focus", "opponent"]);

export function UnitFrame({
  role,
  unit,
  showCast = true,
  portrait = true,
}: {
  role:
    | Exclude<
        FrameRole,
        | "opponents"
        | "team"
        | "unitTooltip"
        | "castBar"
        | "playerBuffs"
        | "playerDebuffs"
        | "controlAlert"
      >
    | "opponent"
    | "teammate";
  unit: Entity | null;
  /** False when the player's cast bar is shown in its own frame instead. */
  showCast?: boolean;
  /** False draws the frame without its round portrait socket (a layout
   * setting); the status then sits in the name plaque. */
  portrait?: boolean;
}) {
  const text = useConfigSelector((c) => c.barText);
  const alerts = useConfigSelector((c) => c.alerts);
  // A unit without a reported resource (and its maximum) keeps a full
  // placeholder bar with no number; no pool size is assumed.
  const hasResource =
    unit !== null && typeof unit.resource === "number" && typeof unit.maxResource === "number";
  const maxResource = hasResource ? (unit.maxResource as number) : 0;
  const resourceValue = hasResource ? (unit.resource as number) : 0;
  const resourceWidth = hasResource ? resourcePercent(resourceValue, maxResource) : unit ? 100 : 0;
  const healthWidth = unit ? Math.min(100, Math.max(0, (unit.health / unit.maxHealth) * 100)) : 0;
  // What shields absorb, drawn past the health it guards (ADR 0103).
  const absorb = unit && !unit.disconnected ? absorbTotal(unit.auras) : 0;
  const shield = unit ? absorbSegment(unit.health, unit.maxHealth, absorb) : null;
  const lockedOut = !unit?.disconnected && (unit?.lockoutRemaining ?? 0) > 0;
  const low = isLowHealth(unit, alerts.lowHealth);
  const lowResource = isLowResource(unit, alerts.lowResource);
  const { trail, heal, endTrail } = useHealthChanges(unit);
  // The art pre-shrunk to about the size this frame is drawn (frame-art.ts).
  const frame = useRef<HTMLElement>(null);
  const art = useFrameArt(frame, !portrait);
  const tickRate = useStore(engine, (s) => s?.tickRate ?? 30);
  // The most severe crowd control holding the unit shows in its portrait
  // (ADR 0064), over a lockout.
  const control = unit?.disconnected ? null : priorityControl(unit?.auras);
  const status = unit?.disconnected ? (
    <span className="unit-status">Disconnected</span>
  ) : unit?.hidden ? (
    // A stealthed enemy beyond its detection radius (ADR 0112).
    <span className="unit-status unseen">Unseen</span>
  ) : control?.control ? (
    <span className="unit-status crowd-control" data-control={control.control}>
      <SpellIcon spell={SPELLS[control.spell]} />
      <span>
        {controlLabel(control.control)} {formatAuraTime(auraSeconds(control, tickRate))}
      </span>
    </span>
  ) : lockedOut ? (
    <span className="unit-status locked-out">
      {unit?.lockoutSchool ? `${unit.lockoutSchool} locked` : "Locked out"}
    </span>
  ) : null;
  return (
    <section
      ref={frame}
      style={art ? ({ "--frame-art": `url("${art}")` } as CSSProperties) : undefined}
      className={`unit-frame ${role}${MIRRORED.has(role) ? " mirrored" : ""}${portrait ? "" : " bare"}${unit?.disconnected ? " disconnected" : ""}${unit?.hidden ? " unseen" : ""}${unit?.stealthed ? " stealthed" : ""}${low ? " low-health" : ""}${lowResource ? " low-resource" : ""}${heal !== null ? " healing" : ""}${control ? " crowd-controlled" : ""}${text.show === "hover" ? " bar-text-hover" : ""}`}
      aria-label={`${role} status`}
    >
      <div className="unit-heading">
        <span className="unit-name">
          <strong title={unit?.name}>{unit?.name ?? "—"}</strong>
        </span>
        {!portrait && status}
      </div>
      {/* The art's round socket: a glow in the unit's side's colour, and its
          status when it has one. */}
      {portrait && <span className="unit-socket">{status}</span>}
      <div
        className="health-track"
        role="meter"
        aria-label={`${role} health`}
        aria-valuemin={0}
        aria-valuemax={unit?.maxHealth ?? 0}
        aria-valuenow={unit?.health ?? 0}
        aria-valuetext={unit ? barText(unit.health, unit.maxHealth, text.style) : undefined}
      >
        <div className="health-fill" style={{ width: `${healthWidth}%` }}>
          {heal !== null && <span key={heal} className="health-heal-wave" />}
          <Spark percent={healthWidth} />
        </div>
        {trail && trail.from > trail.to && (
          <span
            key={trail.key}
            className="health-trail"
            style={{ left: `${trail.to * 100}%`, width: `${(trail.from - trail.to) * 100}%` }}
            onAnimationEnd={endTrail}
          />
        )}
        {shield && (
          <span
            className="health-absorb"
            aria-hidden="true"
            style={{ left: `${shield.left}%`, width: `${shield.width}%` }}
          />
        )}
        <span className="bar-value">
          {unit ? barText(unit.health, unit.maxHealth, text.style) : "—"}
        </span>
      </div>
      <div
        className="resource-track"
        role="meter"
        aria-label={`${role} resource`}
        aria-valuemin={0}
        aria-valuemax={maxResource}
        aria-valuenow={resourceValue}
        aria-valuetext={
          hasResource ? barText(resourceValue, maxResource, text.style) : "No resource reported"
        }
      >
        <div className="resource-fill" style={{ width: `${resourceWidth}%` }}>
          <Spark percent={resourceWidth} />
        </div>
        <span className="bar-value">
          {hasResource ? barText(resourceValue, maxResource, text.style) : "—"}
        </span>
      </div>
      {showCast && (
        <UnitCast
          unitId={unit && !unit.id.startsWith("sample-") ? unit.id : null}
          cast={unit?.cast ?? null}
          who={role}
        />
      )}
    </section>
  );
}
