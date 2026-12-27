import { useLayoutEffect, useRef, useState } from "react";
import { anchorAt, clamp, move, position, snapPoint, type Layout } from "../domain/layout/model";

// Shared viewport-bounded positioning for HUD frames and floating editor windows.
// Drag drafts stay local; only a completed gesture commits to preferences.
// `zoom` (the interface scale) multiplies the layout's own scale when drawn;
// the saved layout keeps its own. `snap` (grid px) snaps moved frames to
// the layout editor's grid; null leaves them free.
export function useMovable(
  value: Layout,
  onChange: (next: Layout) => void,
  enabled: boolean,
  zoom = 1,
  snap: number | null = null,
) {
  const ref = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 260, height: 110 });
  const [viewport, setViewport] = useState({ width: innerWidth, height: innerHeight });
  const [draft, setDraft] = useState<Layout | null>(null);
  const draftRef = useRef<Layout | null>(null);
  const drag = useRef<{ x: number; y: number; layout: Layout } | null>(null);
  const current = draft ?? value;
  const usable = {
    width: Math.max(1, viewport.width - 24),
    height: Math.max(1, viewport.height - 24),
  };
  const scale = Math.max(
    0.1,
    Math.min(current.scale * zoom, usable.width / size.width, usable.height / size.height),
  );
  const coordinates = position({ ...current, scale }, usable, size, zoom);
  const travel = {
    width: usable.width - size.width * scale,
    height: usable.height - size.height * scale,
  };

  // Measure before the browser paints: a frame that mounts mid-game (the
  // player cast bar appears with each cast) must not flash at a position
  // computed from the placeholder size first.
  useLayoutEffect(() => {
    const resize = () => setViewport({ width: innerWidth, height: innerHeight });
    addEventListener("resize", resize);
    const element = ref.current;
    const measure = () => {
      if (element)
        setSize({
          width: Math.max(1, element.offsetWidth),
          height: Math.max(1, element.offsetHeight),
        });
    };
    const observer = new ResizeObserver(measure);
    if (element) {
      observer.observe(element);
      measure();
    }
    return () => {
      removeEventListener("resize", resize);
      observer.disconnect();
    };
  }, [value.visible, enabled]);

  /** `next` with its drawn corner snapped to the grid (when snapping). */
  function snapped(next: Layout): Layout {
    if (snap === null) return next;
    const at = position({ ...next, scale }, usable, size);
    // Snapping works in viewport px; frames sit 12 px in (GRID_INSET).
    const point = snapPoint(
      at.left + 12,
      at.top + 12,
      { width: size.width * scale, height: size.height * scale },
      snap,
      viewport,
    );
    return {
      ...next,
      x: travel.width > 0 ? clamp((point.left - 12) / travel.width, 0, 1) : 0,
      y: travel.height > 0 ? clamp((point.top - 12) / travel.height, 0, 1) : 0,
    };
  }

  /** `value` as fractions alone, where it stands now: what a move starts from. */
  function settled(): Layout {
    if (!value.px) return value;
    const at = position({ ...value, scale }, usable, size, zoom);
    return { ...anchorAt({ ...value, scale }, at.left, at.top, usable, size), scale: value.scale };
  }

  function cancel() {
    drag.current = null;
    draftRef.current = null;
    setDraft(null);
  }

  return {
    ref,
    style: { left: coordinates.left + 12, top: coordinates.top + 12, transform: `scale(${scale})` },
    dragProps: {
      onPointerDown(e: React.PointerEvent<HTMLElement>) {
        if (!enabled || e.button !== 0) return;
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = { x: e.clientX, y: e.clientY, layout: settled() };
      },
      onPointerMove(e: React.PointerEvent<HTMLElement>) {
        const start = drag.current;
        if (!start) return;
        const next = snapped(
          move(start.layout, e.clientX - start.x, e.clientY - start.y, travel.width, travel.height),
        );
        draftRef.current = next;
        setDraft(next);
      },
      onPointerUp() {
        if (draftRef.current) onChange(draftRef.current);
        cancel();
      },
      onPointerCancel: cancel,
      onLostPointerCapture: cancel,
      onKeyDown(e: React.KeyboardEvent<HTMLElement>) {
        if (!enabled) return;
        // Snapping, an arrow moves a whole grid step.
        const step = snap ?? 10;
        const deltas: Record<string, [number, number]> = {
          ArrowLeft: [-step, 0],
          ArrowRight: [step, 0],
          ArrowUp: [0, -step],
          ArrowDown: [0, step],
        };
        const delta = deltas[e.code];
        if (!delta) return;
        e.preventDefault();
        onChange(snapped(move(settled(), ...delta, travel.width, travel.height)));
      },
    },
  };
}
