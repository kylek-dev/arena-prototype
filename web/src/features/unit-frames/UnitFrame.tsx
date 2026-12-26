import { type CSSProperties, useRef } from "react";
import { resourcePercent } from "../../domain/casting";
import { useFrameArt } from "./frame-art";
import { UnitCast } from "../cast-bar/UnitCast";
import { ArenaRows, FrameDr } from "./ArenaRows";
import { FramePart } from "./FramePart";
import { CombatMark, showsCombat } from "./CombatMark";
import { HealthTrails, Spark, useHealthChanges } from "./health-effects";
import { isLowHealth, isLowResource } from "../../domain/units/alerts";
import type { Entity } from "../../domain/units/selection";
import type { FrameRole } from "../../domain/preferences/schema";
import { barText } from "../../domain/units/bar-text";
import {
  costMark,
  finisherMark,
  secondResource,
  spendMark,
  thresholdMark,
} from "../../domain/units/second-resource";
import { classById, resourceLabel } from "../../domain/classes";
import { classEmblem } from "../../domain/class-icons";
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
  // The class's second resource (Dread, Toxicity...) in a thinner bar under
  // the first, with a mark where its finishers open (ADR 0094).
  const second = secondResource(unit);
  const secondWidth = second ? resourcePercent(second.value, second.max) : 0;
  // Where its finishers open, else where a threshold passive turns on,
  // else (a class paying some spells in health) where its resource
  // spells open.
  const mark = second
    ? (finisherMark(unit?.classId, second.id, second.max) ??
      thresholdMark(unit?.classId, second.id, second.max) ??
      costMark(unit?.classId, second.id, second.max))
    : null;
  // The first bar marks where a threshold passive turns on (ADR 0108:
  // Brimming at 80 Flux), else for a class paying some spells in health
  // where its resource spells open (10 Blood), else for a class keeping a
  // beat where its spenders open (10 Cadence), lit once the bar reaches it.
  const first = hasResource ? unit?.resources?.[0] : undefined;
  const firstMark = first
    ? (thresholdMark(unit?.classId, first.id, maxResource) ??
      costMark(unit?.classId, first.id, maxResource) ??
      spendMark(unit?.classId, first.id, maxResource))
    : null;
  const secondText = second ? barText(second.value, second.max, text.style) : undefined;
  const healthWidth = unit ? Math.min(100, Math.max(0, (unit.health / unit.maxHealth) * 100)) : 0;
  // What shields absorb, drawn past the health it guards (ADR 0103).
  const absorb = unit && !unit.disconnected ? absorbTotal(unit.auras) : 0;
  const shield = unit ? absorbSegment(unit.health, unit.maxHealth, absorb) : null;
  const lockedOut = !unit?.disconnected && (unit?.lockoutRemaining ?? 0) > 0;
  const low = isLowHealth(unit, alerts.lowHealth);
  const lowResource = isLowResource(unit, alerts.lowResource);
  const { trails, heal } = useHealthChanges(unit);
  // The art pre-shrunk to about the size this frame is drawn (frame-art.ts).
  const frame = useRef<HTMLElement>(null);
  const art = useFrameArt(frame, !portrait, !!second);
  const tickRate = useStore(engine, (s) => s?.tickRate ?? 30);
  // The most severe crowd control holding the unit shows in its portrait
  // (ADR 0064), over a lockout.
  const control = unit?.disconnected ? null : priorityControl(unit?.auras);
  const controlTime = control ? formatAuraTime(auraSeconds(control, tickRate)) : null;
  const lockTime =
    lockedOut && unit
      ? formatAuraTime(auraSeconds({ remainingTicks: unit.lockoutRemaining ?? 0 }, tickRate))
      : null;
  // The status in words: one line across the health bar in place of its
  // number while it lasts (the user's request of 2026-12-16: no words in
  // the round socket, where they wrapped).
  const statusText = unit?.disconnected
    ? "Disconnected"
    : unit?.hidden
      ? // A stealthed enemy beyond its detection radius (ADR 0112).
        "Unseen"
      : control?.control
        ? `${controlLabel(control.control)} ${controlTime}`
        : lockedOut
          ? `${unit?.lockoutSchool ? `${unit.lockoutSchool} locked` : "Locked out"} ${lockTime}`
          : null;
  const statusKind = unit?.disconnected
    ? "disconnected"
    : unit?.hidden
      ? "unseen"
      : control?.control
        ? "control"
        : lockedOut
          ? "locked"
          : null;
  // Its badge: an icon with a short number, in the socket (or beside the
  // name in a bare frame). A disconnected unit has none: its bars say it.
  const badge = unit?.disconnected ? null : unit?.hidden ? (
    <span className="unit-status unseen" aria-hidden="true">
      <StatusGlyph kind="unseen" />
    </span>
  ) : control?.control ? (
    <span className="unit-status crowd-control" data-control={control.control} aria-hidden="true">
      <SpellIcon spell={SPELLS[control.spell]} />
      <span className="status-time">{controlTime}</span>
    </span>
  ) : lockedOut ? (
    <span className="unit-status locked-out" aria-hidden="true">
      <StatusGlyph kind="locked" />
      <span className="status-time">{lockTime}</span>
    </span>
  ) : null;
  // With no status, the socket shows the unit's class emblem (the user,
  // 2026-12-21): any control, lockout or stealth badge takes its place.
  const classRow = classById(unit?.classId);
  const emblem = !badge && !unit?.disconnected && classRow ? classEmblem(classRow) : undefined;
  const socket =
    badge ??
    (emblem ? (
      <span className="unit-status class-emblem" aria-hidden="true">
        <img src={emblem.x1} srcSet={`${emblem.x1} 1x, ${emblem.x2} 2x`} alt="" draggable={false} />
      </span>
    ) : null);
  return (
    <section
      ref={frame}
      style={
        {
          ...(art ? { "--frame-art": `url("${art}")` } : {}),
        } as CSSProperties
      }
      className={`unit-frame ${role}${MIRRORED.has(role) ? " mirrored" : ""}${portrait ? "" : " bare"}${unit?.disconnected ? " disconnected" : ""}${unit?.hidden ? " unseen" : ""}${unit?.stealthed ? " stealthed" : ""}${low ? " low-health" : ""}${lowResource ? " low-resource" : ""}${heal !== null ? " healing" : ""}${control ? " crowd-controlled" : ""}${text.show === "hover" ? " bar-text-hover" : ""}${second ? " two-resources" : ""}`}
      aria-label={`${role} status`}
    >
      <div className="unit-heading">
        <span className="unit-name">
          <strong title={unit?.name}>{unit?.name ?? "—"}</strong>
        </span>
        {!portrait && badge}
      </div>
      {/* The art's round socket: a glow in the unit's side's colour, and its
          status's badge when it has one. */}
      {portrait && <span className="unit-socket">{socket}</span>}
      <div
        className="health-track"
        role="meter"
        aria-label={`${role} health`}
        aria-valuemin={0}
        aria-valuemax={unit?.maxHealth ?? 0}
        aria-valuenow={unit?.health ?? 0}
        aria-valuetext={
          !unit
            ? undefined
            : unit.disconnected
              ? // Its bars are empty: no health is shown.
                "Disconnected"
              : statusText
                ? `${statusText}, health ${barText(unit.health, unit.maxHealth, text.style)}`
                : barText(unit.health, unit.maxHealth, text.style)
        }
      >
        <div className="health-fill" style={{ width: `${healthWidth}%` }}>
          {heal !== null && <span key={heal} className="health-heal-wave" />}
          <Spark percent={healthWidth} />
        </div>
        <HealthTrails trails={trails} />
        {shield && (
          <span
            className="health-absorb"
            aria-hidden="true"
            style={{ left: `${shield.left}%`, width: `${shield.width}%` }}
          />
        )}
        <span
          className={`bar-value${statusText ? " status" : ""}`}
          data-status={statusKind ?? undefined}
        >
          {statusText ?? (unit ? barText(unit.health, unit.maxHealth, text.style) : "—")}
        </span>
      </div>
      <div
        className={`resource-track${firstMark && resourceValue >= firstMark.min ? " ready" : ""}`}
        data-resource={first?.id}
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
        {firstMark && (
          <span
            className="resource-mark"
            aria-hidden="true"
            style={{ left: `${firstMark.percent}%` }}
          />
        )}
        <span className="bar-value">
          {hasResource ? barText(resourceValue, maxResource, text.style) : "—"}
        </span>
      </div>
      {second && (
        <div className="second-resource">
          <div
            className={`second-resource-track${mark && second.value >= mark.min ? " ready" : ""}`}
            data-resource={second.id}
            role="meter"
            aria-label={`${role} ${resourceLabel(second.id)}`}
            aria-valuemin={0}
            aria-valuemax={second.max}
            aria-valuenow={second.value}
            aria-valuetext={secondText}
          >
            <div className="second-resource-fill" style={{ width: `${secondWidth}%` }}>
              <Spark percent={secondWidth} />
            </div>
            {mark && (
              <span
                className="resource-mark"
                aria-hidden="true"
                style={{ left: `${mark.percent}%` }}
              />
            )}
            <span className="bar-value">{secondText}</span>
          </div>
        </div>
      )}
      {showsCombat(unit) && (
        <FramePart part="combat">
          <CombatMark />
        </FramePart>
      )}
      {/* Arena (enemy) frames: the cast bar on its own row left of the
          frame, and the diminishing returns row under it (the user's
          request of 2026-12-21). */}
      {role === "opponent" && showCast && <ArenaRows unit={unit} />}
      {(role === "target" || role === "focus") && <FrameDr unit={unit} />}
      {showCast && role !== "opponent" && (
        <FramePart part="castBar">
          <UnitCast
            unitId={unit && !unit.id.startsWith("sample-") ? unit.id : null}
            cast={unit?.cast ?? null}
            who={role}
          />
        </FramePart>
      )}
    </section>
  );
}

/** A status's icon where no spell names it (a lockout, an unseen unit):
 * a small line glyph in the status's own colour. Decorative. */
export function StatusGlyph({ kind }: { kind: "locked" | "unseen" }) {
  return (
    <svg className={`status-glyph ${kind}`} viewBox="0 0 16 16" aria-hidden="true">
      {kind === "locked" ? (
        <>
          <path d="M5 7V5a3 3 0 0 1 6 0v2" fill="none" stroke="currentColor" strokeWidth="1.6" />
          <rect x="3.5" y="7" width="9" height="7" rx="1" fill="currentColor" />
        </>
      ) : (
        <>
          <path
            d="M1.5 8s2.5-4.5 6.5-4.5S14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.4"
          />
          <path d="M3 13L13 3" stroke="currentColor" strokeWidth="1.6" />
        </>
      )}
    </svg>
  );
}
