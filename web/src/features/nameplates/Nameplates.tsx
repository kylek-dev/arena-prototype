import { useRef, type CSSProperties, type RefObject } from "react";
import { PLATE_COLORS, stackPlates, TARGET_PLATE_SCALE } from "../../domain/units/nameplate-style";
import { spellLabel } from "../../domain/casting";
import { formatAmount } from "../../domain/numbers";
import { UnitCast } from "../cast-bar/UnitCast";
import { HealthTrails, Spark, useHealthChanges } from "../unit-frames/health-effects";
import { isLowHealth } from "../../domain/units/alerts";
import { absorbSegment, absorbTotal } from "../../domain/units/auras";
import { castEndings } from "../../runtime/cast-endings";
import {
  depthOrder,
  headNameKind,
  headNamePx,
  headNames,
  headNameText,
  plateWorldScale,
  visibleNameplates,
} from "../../domain/units/nameplates";
import type { UnitTag } from "../../domain/units/tags";
import { shortName, type Entity } from "../../domain/units/selection";
import { useConfigSelector } from "../../state/config";
import { draggingSpell, error, interaction, nameplateScene } from "../../state/session";
import { useStore } from "../../state/store";
import { interactUnit, setSpectatorCamera, unitRoster } from "../../runtime/commands";
import { openUnitMenu } from "../../state/unit-menu";

export function Nameplates() {
  const scene = useStore(nameplateScene, (s) => s);
  const preferences = useConfigSelector((c) => c.nameplates);
  const names = useConfigSelector((c) => c.unitNames);
  const style = useConfigSelector((c) => c.nameplateStyle);
  const uiScale = useConfigSelector((c) => c.uiScale);
  const mode = useStore(interaction, (s) => s);
  const dragging = useStore(draggingSpell, (s) => s);
  const failure = useStore(error, (s) => s);
  const press = useRef<{ x: number; y: number } | null>(null);
  // The last frame's stacking order, so stacked plates do not flip.
  const stackOrder = useRef<string[]>([]);
  if (!scene || failure || dragging || mode.layout || mode.quick || mode.capture) return null;
  const roster = unitRoster(scene, null);
  const spectating = Boolean(scene.spectating);
  const selectedId = spectating ? null : roster.target?.id;
  const plates = visibleNameplates(scene.nameplates ?? [], roster, preferences, spectating).map(
    (plate) => {
      const actor = scene.roster?.find((entry) => entry.id === plate.unit.id)?.actor ?? null;
      const pressed = spectating
        ? actor !== null && scene.spectatorFollow === actor
        : plate.unit.id === selectedId;
      return { ...plate, actor, pressed };
    },
  );
  // Stacking works in screen pixels: each plate's box at its drawn size
  // (the bar and the name above it, and a cast bar or lockout hanging under
  // it), the target's larger when enlarged.
  let offsets: Map<string, number> | null = null;
  if (style.stacking === "stack") {
    const endings = castEndings.get();
    const result = stackPlates(
      plates.map((p) => {
        const size =
          (plateWorldScale(p.metre, window.innerHeight, PLATE_WIDTH) ?? uiScale) *
          style.scale *
          (style.enlargeTarget && p.pressed ? TARGET_PLATE_SCALE : 1);
        const name =
          names.others && !p.summon
            ? headNamePx(p.metre, window.innerHeight, names.size)
            : undefined;
        const hanging =
          !!p.unit.cast || endings.has(p.unit.id) || (p.unit.lockoutRemaining ?? 0) > 0;
        return {
          key: p.tag,
          x: p.x * window.innerWidth,
          y: p.y * window.innerHeight,
          width: PLATE_WIDTH * size,
          // A far name stops shrinking before its plate does.
          above: name === undefined ? PLATE_ABOVE * size : PLATE_BAR * size + name * HEAD_NAME_LINE,
          below: hanging ? PLATE_BELOW * size : 0,
        };
      }),
      2,
      stackOrder.current,
    );
    stackOrder.current = result.order;
    offsets = result.offsets;
  } else stackOrder.current = [];
  // Names over heads (ADR 0151): on a unit's plate when it has one, else
  // alone where the plate would stand; the player's own when chosen.
  const standing = headNames(
    scene.nameplates ?? [],
    scene.ownPlate,
    roster,
    { names, plates: preferences },
    spectating,
  );
  const depth = depthOrder([
    ...plates.map((p) => ({ key: p.tag, metre: p.metre, first: p.pressed })),
    ...standing.map((n) => ({ key: `name-${n.key}`, metre: n.metre })),
  ]);
  const pressedAny = plates.some((p) => p.pressed);
  const enemy = PLATE_COLORS[style.enemyColor];
  const friend = PLATE_COLORS[style.friendlyColor];
  return (
    <div
      className={`nameplates${style.enlargeTarget ? " enlarge-target" : ""}${
        style.fadeOthers && pressedAny ? " fade-others" : ""
      }`}
      data-highlight={style.target}
      style={
        {
          "--plate-scale": style.scale,
          "--plate-enemy": enemy.bar,
          "--plate-enemy-spark": enemy.spark,
          "--plate-friendly": friend.bar,
          "--plate-friendly-spark": friend.spark,
        } as CSSProperties
      }
      aria-label="World health bars"
    >
      {plates.map(({ tag, unit, x, y, friendly, summon, actor, pressed, metre }) => {
        // The name keeps its size in the world; the plate around it is drawn
        // scaled, so its size is given at the plate's own scale.
        const px = headNamePx(metre, window.innerHeight, names.size);
        const world = plateWorldScale(metre, window.innerHeight, PLATE_WIDTH);
        const plateSize =
          (world ?? uiScale) *
          style.scale *
          (style.enlargeTarget && pressed ? TARGET_PLATE_SCALE : 1);
        return (
          <Nameplate
            key={tag}
            tag={tag}
            summon={summon}
            unit={unit}
            x={x}
            y={y}
            depth={depth.get(tag)}
            lift={offsets?.get(tag) ?? 0}
            friendly={friendly}
            spectating={spectating}
            pressed={pressed}
            actor={actor}
            press={press}
            named={names.others && !summon}
            namePx={px === undefined ? undefined : px / plateSize}
            world={world}
          />
        );
      })}
      {standing.map(({ key, x, y, text, friendly, player, metre }) => {
        const px = headNamePx(metre, window.innerHeight, names.size);
        return (
          <span
            key={`name-${key}`}
            className={`head-name ${friendly ? (player ? "player" : "npc") : "enemy"}${px === undefined ? "" : " world-sized"}`}
            aria-hidden="true"
            style={
              {
                left: `${x * 100}%`,
                top: `${y * 100}%`,
                zIndex: depth.get(`name-${key}`),
                ...(px === undefined ? {} : { "--name-scale": px / HEAD_NAME_FONT }),
              } as CSSProperties
            }
          >
            {text}
          </span>
        );
      })}
    </div>
  );
}

/** The font size (px) a name sized from the world is drawn at, then scaled
 * (nameplates.css). Never a font size that follows the zoom: evened out by
 * `font-size-adjust`, Chrome draws it up to a fifth larger or smaller from
 * one step to the next, and the names pulse. */
const HEAD_NAME_FONT = 15;
/** A nameplate's box before scaling (px): its width, its bar and the name
 * above it, and the cast bar (or lockout) that can hang under it. */
const PLATE_WIDTH = 92;
const PLATE_ABOVE = 30;
/** Its bar and the gap under the name alone (nameplates.css), and a name's
 * line height. */
const PLATE_BAR = 15;
const HEAD_NAME_LINE = 1.15;
const PLATE_BELOW = 22;

/** One unit's world health bar: health with its spark, heal wave and hit
 * trail, a low-health pulse, the selection's orbiting light, and the cast
 * bar with how the last cast ended. */
function Nameplate({
  tag,
  summon,
  unit,
  x,
  y,
  depth,
  lift,
  friendly,
  spectating,
  pressed,
  actor,
  press,
  named,
  namePx,
  world,
}: {
  tag: UnitTag;
  /** A summon's or companion's smaller plate (ADR 0111). */
  summon: boolean;
  /** What it lies over (`depthOrder`). */
  depth: number | undefined;
  /** How far up stacking moves it (px, zero or negative). */
  lift: number;
  unit: Entity;
  x: number;
  y: number;
  friendly: boolean;
  spectating: boolean;
  pressed: boolean;
  actor: number | null;
  press: RefObject<{ x: number; y: number } | null>;
  /** The plate carries the unit's name over its head (ADR 0151): its
   * display name and title, centred, in its side's colour. */
  named: boolean;
  /** The name's size at the plate's scale (px), so it keeps its size in the
   * world; `undefined` for the fixed size. */
  namePx?: number;
  /** The plate's world scale (`plateWorldScale`), in place of the
   * interface scale; `undefined` for an older engine. */
  world?: number;
}) {
  const activeCast = unit.cast ?? null;
  const ending = useStore(castEndings, (m) => m.has(unit.id));
  // An interrupt's ending plays first; the lockout label follows it.
  const lockedOut =
    !unit.disconnected && !activeCast && !ending && (unit.lockoutRemaining ?? 0) > 0;
  const health = Math.min(100, Math.max(0, (unit.health / unit.maxHealth) * 100));
  // What shields absorb, past the health it guards (ADR 0103).
  const shield = unit.disconnected
    ? null
    : absorbSegment(unit.health, unit.maxHealth, absorbTotal(unit.auras));
  const { trails, heal } = useHealthChanges(unit);
  const lowHealth = useConfigSelector((c) => c.alerts.lowHealth);
  return (
    <button
      type="button"
      className={`nameplate ${friendly ? "friendly" : "enemy"}${summon ? " summon" : ""}${unit.disconnected ? " disconnected" : ""}${isLowHealth(unit, lowHealth) ? " low-health" : ""}${heal !== null ? " healing" : ""}`}
      style={
        {
          left: `${x * 100}%`,
          zIndex: depth,
          top: lift ? `calc(${y * 100}% + ${lift}px)` : `${y * 100}%`,
          ...(world === undefined ? {} : { "--plate-world": world }),
        } as CSSProperties
      }
      aria-label={`${unit.name}${unit.disconnected ? " (disconnected)" : ""} health ${formatAmount(unit.health)}/${formatAmount(unit.maxHealth)}${activeCast ? `, casting ${spellLabel(activeCast.spell)}` : ""}. ${spectating ? "Follow fighter" : friendly ? "Target; more options on Shift-right-click" : "Target; attack on right-click, more options on Shift-right-click"}`}
      aria-pressed={pressed}
      onMouseDown={(e) => {
        press.current = { x: e.clientX, y: e.clientY };
      }}
      onClick={(e) => {
        if (
          !press.current ||
          Math.hypot(e.clientX - press.current.x, e.clientY - press.current.y) < 4
        ) {
          if (spectating && actor !== null) setSpectatorCamera(actor);
          else interactUnit(tag, "target");
        }
        press.current = null;
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        if (spectating) return;
        // Right-click interacts (ADR 0146): an enemy is targeted and
        // attacked, a friend targeted. Shift opens the unit menu (Focus,
        // and an enemy's class guide, ADR 0124).
        if (e.shiftKey)
          openUnitMenu({ tag, unitId: unit.id, x: e.clientX, y: e.clientY, frame: null });
        else interactUnit(tag, "interact");
      }}
    >
      <span className="nameplate-fill" style={{ width: `${health}%` }}>
        {heal !== null && <span key={heal} className="health-heal-wave" />}
        <Spark percent={health} />
      </span>
      <HealthTrails trails={trails} />
      {shield && (
        <span
          className="health-absorb"
          aria-hidden="true"
          style={{ left: `${shield.left}%`, width: `${shield.width}%` }}
        />
      )}
      <span
        className={`nameplate-name${named ? ` head-name ${headNameKind(friendly, unit)}${namePx === undefined ? "" : " world-sized"}` : ""}`}
        aria-hidden="true"
        style={
          named && namePx !== undefined
            ? ({ "--name-scale": namePx / HEAD_NAME_FONT } as CSSProperties)
            : undefined
        }
      >
        {named ? headNameText(unit) : shortName(unit)}
        {unit.disconnected ? " · Disconnected" : ""}
      </span>
      <UnitCast unitId={unit.id} cast={activeCast} who={unit.name} variant="nameplate" />
      {lockedOut && (
        <span className="nameplate-lockout" aria-hidden="true">
          {unit.lockoutSchool ? `${unit.lockoutSchool} locked` : "Locked"}
        </span>
      )}
    </button>
  );
}
