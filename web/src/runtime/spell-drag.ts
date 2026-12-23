import {
  place,
  placeRiteInBars,
  removeAssignment,
  type Bar,
  type Placement,
} from "../domain/action-bars/model";
import { blocksGameplay, draggingSpell, pressingSpell, spellDragPreview } from "../state/session";
import { config, preferences, updateConfig } from "../state/config";

type SpellPress = {
  pointerId: number;
  source: HTMLElement;
  profile: string;
  x: number;
  y: number;
  assignment: Placement;
  /** A rite carried instead of the spell (`assignment.ability` is the
   * spell it shows, for the drag preview). */
  rite?: string;
};

/** Rite `rite` dropped on `slot`: placed there; moved from `source` unless
 * copied (a slot holding something else swaps it into the source). */
function dropRite(bars: Bar[], rite: string, slot: string, source?: string, copy?: boolean) {
  if (source === slot) return bars;
  const to = bars.flatMap((b) => b.slots).find((s) => s.id === slot);
  if (!to) return bars;
  let next = placeRiteInBars(bars, slot, rite);
  if (source && !copy) {
    next = next.map((b) => ({
      ...b,
      slots: b.slots.map((s) =>
        s.id === source
          ? to.rite
            ? { id: s.id, ability: null, rite: to.rite }
            : { id: s.id, ability: to.ability }
          : s,
      ),
    }));
  }
  return next;
}

let press: SpellPress | null = null;
let suppressClick = false;
const DRAG_THRESHOLD = 4;

// Pointer capture keeps the gesture on the source even over the Bevy canvas.
// Do not depend on native HTML dragstart or steal focus during an armed press.
type SpellPointerPress = Pick<
  PointerEvent,
  "button" | "pointerId" | "clientX" | "clientY" | "shiftKey" | "preventDefault"
> & { currentTarget: HTMLElement };

export function beginSpellPress(event: SpellPointerPress, assignment: Placement, rite?: string) {
  if (event.button !== 0 || config().assignmentsLocked || blocksGameplay()) return;
  event.preventDefault();
  endDrag();
  suppressClick = false;
  press = {
    pointerId: event.pointerId,
    source: event.currentTarget,
    profile: preferences.get().active,
    x: event.clientX,
    y: event.clientY,
    assignment: { ...assignment, copy: event.shiftKey },
    rite,
  };
  pressingSpell.set(true);
  event.currentTarget.setPointerCapture(event.pointerId);
}

export function endDrag() {
  const previous = press;
  press = null;
  pressingSpell.set(false);
  spellDragPreview.set(null);
  draggingSpell.set(false);
  if (previous?.source.hasPointerCapture?.(previous.pointerId)) {
    previous.source.releasePointerCapture(previous.pointerId);
  }
}

function targetAt(x: number, y: number) {
  return document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-spell-drop-slot], canvas");
}

/** How wide the carried icon is: as the slot it is over, else the one it
 * came from, else any on the bars, whatever scale those are drawn at. */
function slotSize(over: HTMLElement | null | undefined, source: HTMLElement): number | null {
  const slot = [over, source, document.querySelector<HTMLElement>("[data-spell-drop-slot]")].find(
    (element) => element?.dataset.spellDropSlot,
  );
  return slot?.getBoundingClientRect().width || null;
}

export function installSpellDragging(canvas: HTMLCanvasElement) {
  const controller = new AbortController();
  const options = { signal: controller.signal, capture: true };

  function cancel() {
    if (press) suppressClick = true;
    endDrag();
  }

  document.addEventListener(
    "pointermove",
    (event) => {
      if (!press || press.pointerId !== event.pointerId) return;
      if (
        !draggingSpell.get() &&
        Math.hypot(event.clientX - press.x, event.clientY - press.y) < DRAG_THRESHOLD
      )
        return;
      event.preventDefault();
      draggingSpell.set(true);
      suppressClick = true;
      const target = targetAt(event.clientX, event.clientY);
      spellDragPreview.set({
        x: event.clientX,
        y: event.clientY,
        target: target?.dataset.spellDropSlot ?? null,
        ability: press.assignment.ability,
        size: slotSize(target, press.source),
      });
    },
    options,
  );

  document.addEventListener(
    "pointerup",
    (event) => {
      const current = press;
      if (!current || current.pointerId !== event.pointerId) return;
      // A coalesced/very fast gesture may reach pointerup without a move event.
      if (
        draggingSpell.get() ||
        Math.hypot(event.clientX - current.x, event.clientY - current.y) >= DRAG_THRESHOLD
      ) {
        event.preventDefault();
        draggingSpell.set(true);
        suppressClick = true;
        const target = targetAt(event.clientX, event.clientY);
        if (
          !blocksGameplay() &&
          !config().assignmentsLocked &&
          preferences.get().active === current.profile
        ) {
          const slot = target?.dataset.spellDropSlot;
          const rite = current.rite;
          if (rite) {
            const copy = current.assignment.copy || event.shiftKey;
            const source = current.assignment.source;
            updateConfig((c) => {
              const bars = slot
                ? dropRite(c.bars, rite, slot, source, copy)
                : target === canvas && source
                  ? // Dropped on the world: the rite leaves its slot.
                    c.bars.map((b) => ({
                      ...b,
                      slots: b.slots.map((s) =>
                        s.id === source && s.rite === rite ? { id: s.id, ability: null } : s,
                      ),
                    }))
                  : c.bars;
              return bars === c.bars ? c : { ...c, bars };
            });
          } else if (slot) {
            updateConfig((c) => {
              const bars = place(c.bars, slot, {
                ...current.assignment,
                copy: current.assignment.copy || event.shiftKey,
              });
              return bars === c.bars ? c : { ...c, bars };
            });
          } else if (target === canvas && current.assignment.source) {
            updateConfig((c) => {
              const bars = removeAssignment(
                c.bars,
                current.assignment.source!,
                current.assignment.ability,
              );
              return bars === c.bars ? c : { ...c, bars };
            });
          }
        }
      }
      endDrag();
    },
    options,
  );

  document.addEventListener(
    "pointercancel",
    (event) => {
      if (press?.pointerId === event.pointerId) cancel();
    },
    options,
  );
  document.addEventListener(
    "lostpointercapture",
    (event) => {
      if (press?.pointerId === event.pointerId) cancel();
    },
    options,
  );
  document.addEventListener(
    "pointerdown",
    () => {
      suppressClick = false;
    },
    options,
  );
  window.addEventListener(
    "click",
    (event) => {
      if (!suppressClick) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      suppressClick = false;
    },
    options,
  );
  window.addEventListener(
    "keydown",
    (event) => {
      if (press && event.code === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        cancel();
      } else if (!press) {
        suppressClick = false;
      }
    },
    options,
  );
  window.addEventListener("blur", cancel, { signal: controller.signal });
  document.addEventListener(
    "visibilitychange",
    () => {
      if (document.hidden) cancel();
    },
    options,
  );

  return () => {
    controller.abort();
    cancel();
    suppressClick = false;
  };
}
