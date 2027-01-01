import { useLayoutEffect, useRef } from "react";
import { CastTimeline } from "../../domain/cast-bar";
import {
  castFill,
  castProgress,
  channelOf,
  pulseMarks,
  spellLabel,
  type ActiveCast,
} from "../../domain/casting";
import { castBarAnimator } from "../../runtime/cast-bar-animation";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { CastIcon } from "./CastIcon";
import { SparkLight } from "../unit-frames/health-effects";

/**
 * A cast bar that fills smoothly every frame from the cast's progress and
 * duration, instead of jumping with each throttled HUD snapshot. It mounts
 * when a cast starts and unmounts when it ends or is interrupted, so both
 * snap immediately. `frame` is the unit-frame bar; `nameplate` the compact
 * world bar. A channel (ADR 0115) drains from full in its own colour, the
 * frame bar marked between its pulses. The spell's picture stands left of it.
 * A cast no interrupt can stop is violet and its picture is set in a shield,
 * for as long as that lasts.
 */
export function CastBar(
  props:
    | { cast: ActiveCast; variant: "nameplate" }
    /** `label` is the frame progress bar's accessible name. */
    | { cast: ActiveCast; variant: "frame"; label: string },
) {
  const { cast } = props;
  const tickRate = useStore(engine, (s) => s?.tickRate ?? 30);
  const timeline = useRef<CastTimeline | null>(null);
  timeline.current ??= new CastTimeline();
  const fill = useRef<HTMLDivElement & HTMLSpanElement>(null);
  const time = useRef<HTMLSpanElement>(null);
  const paint = useRef((now: number) => {
    const visual = timeline.current!.visual(now);
    const shown = castFill(spellRef.current, visual.progress);
    if (fill.current) fill.current.style.width = `${shown * 100}%`;
    const text = `${visual.remaining.toFixed(1)}s`;
    if (time.current && time.current.textContent !== text) time.current.textContent = text;
    return visual.active && !visual.settled;
  });

  const { spell, remainingTicks, totalTicks } = cast;
  const spellRef = useRef(spell);
  spellRef.current = spell;
  const channel = channelOf(spell) !== null;
  const guarded = cast.guarded === true;
  const kind = `${channel ? " channel" : ""}${guarded ? " guarded" : ""}`;
  useLayoutEffect(() => {
    timeline.current!.observe(
      { cast: { spell, remainingTicks, totalTicks }, tickRate },
      castBarAnimator.now(),
    );
    paint.current(castBarAnimator.now());
    castBarAnimator.wake();
  }, [spell, remainingTicks, totalTicks, tickRate]);
  useLayoutEffect(() => castBarAnimator.subscribe((now) => paint.current(now)), []);

  if (props.variant === "nameplate") {
    return (
      <span className={`nameplate-cast${kind}`} aria-hidden="true">
        <span ref={fill} className="nameplate-cast-fill">
          <SparkLight />
        </span>
        <span className="nameplate-cast-label">{spellLabel(spell)}</span>
        <CastIcon spell={spell} guarded={guarded} />
      </span>
    );
  }
  return (
    <div
      className={`cast-track${kind}`}
      role="progressbar"
      aria-label={guarded ? `${props.label}, cannot be interrupted` : props.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(castFill(spell, castProgress(cast)) * 100)}
    >
      <div ref={fill} className="cast-fill">
        <SparkLight />
      </div>
      {channel && (
        <span className="cast-pulses" aria-hidden="true">
          {pulseMarks(spell).map((at) => (
            <span key={at} className="cast-pulse" style={{ left: `${at * 100}%` }} />
          ))}
        </span>
      )}
      <span className="cast-label">
        <span>{spellLabel(spell)}</span>
        <span ref={time} />
      </span>
      <CastIcon spell={spell} guarded={guarded} />
    </div>
  );
}
