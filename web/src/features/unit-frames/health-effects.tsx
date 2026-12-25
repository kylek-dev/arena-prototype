import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { flickers } from "../../runtime/spark-flicker";
import type { Entity } from "../../domain/units/selection";

// Health reactions shared by the unit frames and the nameplates.

/** How long a heal's growth and wave play (ms); see unit-frames.css. */
const HEAL_MS = 700;

/** Health regained out of combat (ADR 0191) rises in small steps, each this
 * soon (ms) after the last and no larger than this share: it grows the bar
 * without a wave per step. */
const STEADY_MS = 300;
const STEADY_SHARE = 0.03;

/** How long a hit's trail stays (ms): its 250 ms hold and 900 ms drain in
 * unit-frames.css. A timer removes it, not the animation's end, which never
 * comes with animations off (reduced motion left trails standing, 2026-12-22). */
export const TRAIL_MS = 1150;
/** At most this many hits' trails at once; the oldest goes first. */
const MAX_TRAILS = 8;

/** A hit's loss drawn behind the health, from `to` up to `from` (0–1). */
export type Trail = { key: number; from: number; to: number };

/**
 * The frame's reactions to its unit's health changing: a heal grows the
 * bar with a wave; each hit leaves its own trail that drains away on its
 * own clock, so steady hits do not keep one trail alive (the user,
 * 2026-12-22). A different unit in the frame (a new target) starts without
 * either.
 */
export function useHealthChanges(unit: Entity | null) {
  const previous = useRef<{ id: string; health: number } | null>(null);
  const counter = useRef(0);
  const lastRise = useRef(Number.NEGATIVE_INFINITY);
  const timers = useRef(new Set<ReturnType<typeof setTimeout>>());
  const [trails, setTrails] = useState<Trail[]>([]);
  const [heal, setHeal] = useState<number | null>(null);
  const id = unit?.id ?? null;
  const health = unit?.health ?? 0;
  const max = unit?.maxHealth ?? 1;
  useLayoutEffect(() => {
    const before = previous.current;
    previous.current = id === null ? null : { id, health };
    if (!before || before.id !== id) {
      lastRise.current = Number.NEGATIVE_INFINITY;
      setTrails([]);
      setHeal(null);
      return;
    }
    if (health < before.health) {
      const key = ++counter.current;
      const trail = { key, from: before.health / max, to: health / max };
      setTrails((ts) => [...ts, trail].slice(-MAX_TRAILS));
      const timer = setTimeout(() => {
        timers.current.delete(timer);
        setTrails((ts) => ts.filter((t) => t.key !== key));
      }, TRAIL_MS);
      timers.current.add(timer);
      setHeal(null);
    } else if (health > before.health) {
      const now = performance.now();
      const steady =
        now - lastRise.current <= STEADY_MS && health - before.health <= max * STEADY_SHARE;
      lastRise.current = now;
      if (steady) return;
      setHeal(++counter.current);
      setTrails([]);
    }
  }, [id, health, max]);
  useEffect(() => {
    const pending = timers.current;
    return () => {
      for (const timer of pending) clearTimeout(timer);
      pending.clear();
    };
  }, []);
  useEffect(() => {
    if (heal === null) return;
    const timer = setTimeout(() => setHeal(null), HEAL_MS);
    return () => clearTimeout(timer);
  }, [heal]);
  return { trails, heal };
}

/** Each hit's trail behind a health fill. */
export function HealthTrails({ trails }: { trails: readonly Trail[] }) {
  return (
    <>
      {trails.map((trail) =>
        trail.from > trail.to ? (
          <span
            key={trail.key}
            className="health-trail"
            style={{
              left: `${trail.to * 100}%`,
              width: `${(trail.from - trail.to) * 100}%`,
            }}
          />
        ) : null,
      )}
    </>
  );
}

/** The spark on a fill's leading edge: not on an empty or full bar. */
export function Spark({ percent }: { percent: number }) {
  return percent > 0 && percent < 100 ? <SparkLight /> : null;
}

/** The spark itself, flickering (`spark-flicker.ts`). */
export function SparkLight() {
  return <span ref={flickers} className="bar-spark" aria-hidden="true" />;
}
