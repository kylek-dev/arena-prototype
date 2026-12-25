import { type CSSProperties, createContext, type ReactNode, useContext, useRef } from "react";
import {
  clampPart,
  type FramePart as Part,
  type PartFrame,
  type PartLayout,
  partOf,
  partStep,
  snapPart,
} from "../../domain/layout/frame-parts";
import type { Layout } from "../../domain/layout/model";
import { useConfigSelector } from "../../state/config";
import { partDraft, selectedPart, setPart } from "../../state/frame-parts";
import { selectedLayout } from "../../state/session";
import { useStore } from "../../state/store";
import "./frame-parts.css";

/** The placed frame whose parts are drawn inside. Without one (the
 * spectator's lists) every part is at its built-in place. */
export const PartsOf = createContext<{
  id: PartFrame;
  layout: Layout;
  editing: boolean;
} | null>(null);

/** Whether the frame's buffs and debuffs each have their own place, rather
 * than the buffs following the debuffs. */
export function useSplitAuras(): boolean {
  const frame = useContext(PartsOf);
  return !!frame && (frame.editing || !!(frame.layout.parts?.buffs || frame.layout.parts?.debuffs));
}
/** The side a row of icons fills from. */
export function useIconAlign(part: Part, builtIn: "start" | "end"): "start" | "end" {
  const frame = useContext(PartsOf);
  const grow = frame && partOf(frame.layout.parts, frame.id, part).grow;
  return grow ? (grow === "left" ? "end" : "start") : builtIn;
}

/**
 * One part of a unit frame (ADR 0202), at its built-in place (its class's
 * styles) moved and sized as the player set it. While the layout is edited
 * and its frame selected it can be dragged, and shows even when turned off.
 */
export function FramePart({
  part,
  className = "",
  children,
}: {
  part: Part;
  className?: string;
  children: ReactNode;
}) {
  const frame = useContext(PartsOf);
  const draft = useStore(partDraft, (d) =>
    d && d.frame === frame?.id && d.part === part ? d.place : null,
  );
  const open = useStore(selectedLayout, (id) => !!frame?.editing && id === frame.id);
  const selected = useStore(
    selectedPart,
    (s) => open && s?.frame === frame?.id && s?.part === part,
  );
  const grid = useConfigSelector((c) => c.layoutGrid);
  const drag = useRef<{ x: number; y: number; move(dx: number, dy: number): PartLayout } | null>(
    null,
  );
  if (!frame) return <div className={`frame-part part-${part} ${className}`}>{children}</div>;
  const saved = partOf(frame.layout.parts, frame.id, part);
  const place = draft ?? saved;
  if (!place.visible && !open) return null;
  const moved = place.x !== 0 || place.y !== 0 || place.scale !== 1;
  const style: CSSProperties | undefined = moved
    ? { transform: `translate(${place.x}px, ${place.y}px) scale(${place.scale})` }
    : undefined;
  const classes = `frame-part part-${part} ${className}`;
  if (!open)
    return (
      <div className={classes} style={style}>
        {children}
      </div>
    );
  const stop = () => {
    drag.current = null;
    partDraft.set(null);
  };
  return (
    <div
      className={`${classes} part-open${selected ? " part-selected" : ""}${place.visible ? "" : " part-off"}`}
      style={style}
      data-part={part}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        // The part, not its frame, is what moves.
        e.preventDefault();
        e.stopPropagation();
        const placed = e.currentTarget.closest<HTMLElement>(".placed");
        placed?.focus();
        selectedPart.set({ frame: frame.id, part });
        if (frame.layout.locked) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        const art = (
          e.currentTarget.closest(".unit-entry-preview") ?? placed
        )?.querySelector<HTMLElement>(".unit-frame");
        if (!art) return;
        const box = e.currentTarget.getBoundingClientRect();
        const room = art.getBoundingClientRect();
        // How large the frame is drawn: parts are placed in its own px.
        const zoom = room.width / art.offsetWidth || 1;
        const base = {
          left: (box.left - room.left) / zoom - saved.x,
          top: (box.top - room.top) / zoom - saved.y,
        };
        const size = { width: box.width / zoom, height: box.height / zoom };
        drag.current = {
          x: e.clientX,
          y: e.clientY,
          move(dx, dy) {
            const free = { x: saved.x + dx / zoom, y: saved.y + dy / zoom };
            const at = grid.snap
              ? snapPart(
                  free,
                  base,
                  size,
                  { width: room.width / zoom, height: room.height / zoom },
                  partStep(grid.size),
                )
              : free;
            return clampPart({ ...saved, ...at });
          },
        };
      }}
      onPointerMove={(e) => {
        const start = drag.current;
        if (!start) return;
        partDraft.set({
          frame: frame.id,
          part,
          place: start.move(e.clientX - start.x, e.clientY - start.y),
        });
      }}
      onPointerUp={() => {
        const at = partDraft.get();
        if (drag.current && at) setPart(frame.id, part, at.place);
        stop();
      }}
      onPointerCancel={stop}
      onLostPointerCapture={stop}
    >
      {children}
    </div>
  );
}
