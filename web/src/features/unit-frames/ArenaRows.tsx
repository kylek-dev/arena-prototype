import { type CSSProperties, useContext } from "react";
import type { DiminishingEntry, DrCategory, RosterEntry } from "../../bridge/snapshot";
import type { ActiveCast } from "../../domain/casting";
import { SPELLS } from "../../domain/abilities/catalog";
import { shortName, type Entity } from "../../domain/units/selection";
import { useConfigSelector } from "../../state/config";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { SpellIcon } from "../abilities/SpellIcon";
import { UnitCast } from "../cast-bar/UnitCast";
import { FramePart, PartsOf, useIconAlign } from "./FramePart";
import "./arena-rows.css";

/** A badge's full sweep when the engine sends no `windowMs` (an older
 * engine): `diminishing_returns.reset_window_ms` in assets/data/combat.toml. */
export const DR_WINDOW_MS = 20_000;

/** A diminished kind's short name on its badge, and in full for assistive
 * technology. */
export const DR_LABELS: Record<DrCategory, { short: string; full: string }> = {
  stun: { short: "Stun", full: "Stun" },
  incapacitate: { short: "Incap", full: "Incapacitate" },
  fear: { short: "Fear", full: "Fear" },
  silence: { short: "Silence", full: "Silence" },
  root: { short: "Root", full: "Root" },
  disarm: { short: "Disarm", full: "Disarm" },
  displacement: { short: "Knock", full: "Knockback" },
};

/** Each kind's painted icon (assets/ui/dr/<kind>.webp, the user's pick of
 * 2026-12-21); Vite fingerprints the URLs. */
const DR_FILES = import.meta.glob("../../../../assets/ui/dr/*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;
export const DR_ICONS: Partial<Record<DrCategory, string>> = Object.fromEntries(
  Object.entries(DR_FILES).map(([path, url]) => [path.replace(/^.*\/|\.webp$/g, ""), url]),
);

/** What the next control of a kind does: half, a quarter, or nothing. */
export function drStep(next: number): { label: string; kind: "half" | "quarter" | "immune" } {
  if (next <= 0) return { label: "Immune", kind: "immune" };
  if (next <= 25) return { label: "1/4", kind: "quarter" };
  return { label: "1/2", kind: "half" };
}

/** The step's mark on the small icon: half, a quarter, or immune. */
const DR_MARKS = { half: "\u00bd", quarter: "\u00bc", immune: "\u2715" } as const;

/** Seconds until a kind resets, rounded up, as the badge counts them. */
export function drSeconds(ms: number): number {
  return Math.max(0, Math.ceil(ms / 1000));
}

/** The layout preview's sample: one kind at half, one at a quarter. */
const SAMPLE_DR: DiminishingEntry[] = [
  { category: "stun", next: 50, ms: 14_000 },
  { category: "fear", next: 25, ms: 6_000 },
];
const SAMPLE_CAST: ActiveCast = { spell: "rift_bolt", remainingTicks: 20, totalTicks: 45 };

/**
 * An arena (enemy) frame's diminishing-returns row, under the frame (the
 * user's request of 2026-12-21): a badge per kind with a running window,
 * named, tinted by what the next control of it does (1/2, 1/4, Immune),
 * with a sweep and the seconds until it resets.
 */
export function DrRow({ entries }: { entries: readonly DiminishingEntry[] }) {
  const size = useConfigSelector((c) => c.arenaDrSize);
  const align = useIconAlign("dr", "end");
  if (!entries.length) return null;
  return (
    <ul
      className="dr-row"
      data-align={align}
      aria-label="Diminishing returns"
      style={{ "--dr-size": `${size}px` } as CSSProperties}
    >
      {entries.map((entry) => {
        const step = drStep(entry.next);
        const seconds = drSeconds(entry.ms);
        const left = Math.min(1, Math.max(0, entry.ms / (entry.windowMs || DR_WINDOW_MS)));
        const label = DR_LABELS[entry.category];
        return (
          <li
            key={entry.category}
            className={`dr-badge ${step.kind}`}
            data-category={entry.category}
            style={{ "--dr-left": left } as CSSProperties}
            aria-label={`${label.full}: next ${
              step.kind === "immune" ? "immune" : `lasts ${step.label}`
            }, resets in ${seconds} seconds`}
          >
            {DR_ICONS[entry.category] ? (
              <img className="dr-icon" src={DR_ICONS[entry.category]} alt="" draggable={false} />
            ) : (
              <span className="dr-name" aria-hidden="true">
                {label.short}
              </span>
            )}
            <span className="dr-sweep" aria-hidden="true" />
            <span className="dr-step" aria-hidden="true">
              {DR_MARKS[step.kind]}
            </span>
            <span className="dr-time" aria-hidden="true">
              {seconds}
            </span>
          </li>
        );
      })}
    </ul>
  );
}

/** The name of the unit an actor is, as the cast bar shows it: "you" for
 * the player (not while spectating), else its short name; null when the
 * actor is not on the roster or its pets. */
function useCastTargetName(actor: number | undefined): string | null {
  return useStore(engine, (s) => {
    if (!s || actor === undefined) return null;
    const unit =
      s.roster?.find((entry) => entry.actor === actor) ??
      s.summons?.find((entry) => entry.actor === actor);
    if (!unit) return null;
    if (unit.id === s.player.id && !s.spectating) return "you";
    return shortName(unit);
  });
}

/**
 * An arena frame's cast bar on its own row, left of the frame and outside
 * it, so moving the frame moves it (the user's request of 2026-12-21): the
 * spell's icon, its name and progress, and (a setting, on by default) who
 * it is aimed at.
 */
export function ArenaCast({
  unitId,
  cast,
  castTarget,
}: {
  unitId: string | null;
  cast: ActiveCast | null;
  castTarget?: number;
}) {
  const showTarget = useConfigSelector((c) => c.arenaCastTarget);
  const named = useCastTargetName(castTarget);
  const target = unitId === null && cast ? "you" : named;
  return (
    <FramePart part="castBar" className="arena-cast">
      {cast && (
        <span className="arena-cast-icon" aria-hidden="true">
          <SpellIcon spell={SPELLS[cast.spell]} />
        </span>
      )}
      <div className="arena-cast-body">
        <UnitCast unitId={unitId} cast={cast} who="opponent" />
        {cast && showTarget && target && (
          <span className={`arena-cast-target${target === "you" ? " you" : ""}`}>
            <span aria-hidden="true">→ </span>
            <span className="arena-sr">at </span>
            {target}
          </span>
        )}
      </div>
    </FramePart>
  );
}

/** A frame's diminishing returns part, with room for a badge of every kind. */
function DrPart({ entries }: { entries: readonly DiminishingEntry[] }) {
  const size = useConfigSelector((c) => c.arenaDrSize);
  return (
    <FramePart part="dr">
      <div style={{ width: (size + 3) * Object.keys(DR_LABELS).length - 3 }}>
        <DrRow entries={entries} />
      </div>
    </FramePart>
  );
}

/** The target's or focus's diminishing returns, above its frame, once the
 * player turns them on (ADR 0202). */
export function FrameDr({ unit }: { unit: Entity | null }) {
  const placed = useContext(PartsOf);
  if (!placed || !unit) return null;
  const sample = unit.id.startsWith("sample-");
  return <DrPart entries={sample ? SAMPLE_DR : ((unit as Partial<RosterEntry>).dr ?? [])} />;
}

/** Both arena rows for an opponent frame: live from its roster entry, or
 * the layout preview's samples. */
export function ArenaRows({ unit }: { unit: Entity | null }) {
  if (!unit) return null;
  const sample = unit.id.startsWith("sample-");
  const entry = unit as Partial<RosterEntry>;
  return (
    <>
      <ArenaCast
        unitId={sample ? null : unit.id}
        cast={sample ? SAMPLE_CAST : (unit.cast ?? null)}
        castTarget={entry.castTarget}
      />
      <DrPart entries={sample ? SAMPLE_DR : (entry.dr ?? [])} />
    </>
  );
}
