import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { BAG_COLUMNS, physicalItems } from "../../domain/bags";
import {
  itemMatches,
  kindAbout,
  kindName,
  rarityName,
  type Inventory,
  type Item,
} from "../../domain/rewards";
import { bagLayouts, bagSlotsFor, keepBagSlots, moveBagItem } from "../../state/bags";
import { useStore } from "../../state/store";
import { Hint, TooltipCard } from "../../ui/Tooltip";
import { DropRates } from "./DropRates";
import { ItemIcon } from "./ItemIcon";

/** Pixels a press must travel before it becomes a drag (the action bar's). */
const DRAG_THRESHOLD = 4;
/** A dragged item within this many pixels of the panel's top or bottom edge
 * scrolls it, by at most this many pixels a frame. */
const EDGE = 48;
const EDGE_STEP = 9;

type Drag = { from: number; x: number; y: number };

const describe = (item: Item) =>
  `${item.name}, ${rarityName(item.rarity).toLowerCase()} ${kindName(item.kind).toLowerCase()}`;

/** The slot under a point, from its `data-bag-slot`. */
function slotAt(x: number, y: number): number | null {
  const slot = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-bag-slot]");
  return slot ? Number(slot.dataset.bagSlot) : null;
}

/** Scrolls the panel `inside` is in while `y` is near its edge; returns how
 * far, 0 when nothing moved. */
function edgeScroll(inside: Element | null, y: number): number {
  const panel = inside?.closest(".play-tab-panel");
  if (!panel) return 0;
  const { top, bottom } = panel.getBoundingClientRect();
  const into = y < top + EDGE ? y - top - EDGE : y > bottom - EDGE ? y - bottom + EDGE : 0;
  if (into === 0) return 0;
  const before = panel.scrollTop;
  panel.scrollTop += Math.max(-1, Math.min(1, into / EDGE)) * EDGE_STEP;
  return panel.scrollTop - before;
}

/** The bags (ADR 0153): the physical items in a grid of square slots,
 * arranged like the action bars, which scrolls in its panel. Drag an item to another slot to move it,
 * onto an item to swap them; or from the keyboard, Enter picks an item up,
 * the arrow keys choose a slot, Enter puts it there and Escape puts it
 * back. The arrangement is kept per account in this browser. A search dims
 * what it does not find, so nothing leaves its place, and scrolls to the
 * first item it does. */
export function Bags({
  read,
  account,
  query,
}: {
  read: Inventory;
  account: string;
  query: string;
}) {
  useStore(bagLayouts, (layouts) => layouts[account]);
  const items = useMemo(() => physicalItems(read.items), [read.items]);
  const slots = bagSlotsFor(account, items);
  const layout = slots.join(",");
  // New items take their slots, and gone ones leave theirs, for good.
  useEffect(() => {
    keepBagSlots(account, bagSlotsFor(account, items));
  }, [account, items, layout]);
  const byId = new Map(items.map((item) => [item.id, item]));
  const [focus, setFocus] = useState(0);
  const [held, setHeld] = useState<number | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [over, setOver] = useState<number | null>(null);
  const [said, setSaid] = useState("");
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const ending = useRef<(() => void) | null>(null);
  useEffect(() => () => ending.current?.(), []);
  const focused = Math.min(focus, slots.length - 1);
  const asked = query.trim();
  const isFound = (id: string | null) => {
    const item = byId.get(id ?? "");
    return !!item && itemMatches(asked, item);
  };
  const firstFound = asked ? slots.findIndex(isFound) : -1;
  useEffect(() => {
    if (firstFound >= 0) buttons.current[firstFound]?.scrollIntoView?.({ block: "nearest" });
  }, [firstFound]);

  function place(from: number, to: number) {
    const moving = byId.get(slots[from] ?? "");
    if (!moving || from === to) return;
    const other = byId.get(slots[to] ?? "");
    moveBagItem(account, items, from, to);
    setSaid(
      other
        ? `Swapped ${moving.name} with ${other.name}.`
        : `Moved ${moving.name} to slot ${to + 1}.`,
    );
  }

  function press(event: PointerEvent<HTMLButtonElement>, index: number) {
    if (event.button !== 0 || !slots[index]) return;
    event.preventDefault();
    ending.current?.();
    const start = { x: event.clientX, y: event.clientY, pointerId: event.pointerId };
    let moved = false;
    // The slot under a pointer held at the edge changes as the bags scroll.
    let at = start;
    let frame = 0;
    const scroll = () => {
      if (edgeScroll(buttons.current[index], at.y) !== 0) setOver(slotAt(at.x, at.y));
      frame = requestAnimationFrame(scroll);
    };
    const move = (e: globalThis.PointerEvent) => {
      if (e.pointerId !== start.pointerId) return;
      if (!moved && Math.hypot(e.clientX - start.x, e.clientY - start.y) < DRAG_THRESHOLD) return;
      if (!moved) frame = requestAnimationFrame(scroll);
      moved = true;
      at = { ...start, x: e.clientX, y: e.clientY };
      setDrag({ from: index, x: e.clientX, y: e.clientY });
      setOver(slotAt(e.clientX, e.clientY));
    };
    const up = (e: globalThis.PointerEvent) => {
      if (e.pointerId !== start.pointerId) return;
      if (moved || Math.hypot(e.clientX - start.x, e.clientY - start.y) >= DRAG_THRESHOLD) {
        const to = slotAt(e.clientX, e.clientY);
        if (to !== null) place(index, to);
      }
      end();
    };
    const end = () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("pointermove", move, true);
      document.removeEventListener("pointerup", up, true);
      document.removeEventListener("pointercancel", end, true);
      ending.current = null;
      setDrag(null);
      setOver(null);
    };
    document.addEventListener("pointermove", move, true);
    document.addEventListener("pointerup", up, true);
    document.addEventListener("pointercancel", end, true);
    ending.current = end;
  }

  function key(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const last = slots.length - 1;
    const go = (to: number) => {
      const next = Math.max(0, Math.min(last, to));
      setFocus(next);
      buttons.current[next]?.focus();
    };
    switch (event.key) {
      case "ArrowRight":
        go(index + 1);
        break;
      case "ArrowLeft":
        go(index - 1);
        break;
      case "ArrowDown":
        go(index + BAG_COLUMNS);
        break;
      case "ArrowUp":
        go(index - BAG_COLUMNS);
        break;
      case "Home":
        go(0);
        break;
      case "End":
        go(last);
        break;
      case "Enter":
      case " ":
        if (held === null) {
          const item = byId.get(slots[index] ?? "");
          if (!item) return;
          setHeld(index);
          setSaid(
            `Picked up ${item.name}. Choose a slot with the arrow keys and press Enter to put it there, or Escape to put it back.`,
          );
        } else {
          if (held === index) setSaid("Put back.");
          else place(held, index);
          setHeld(null);
        }
        break;
      case "Escape":
        if (held === null) return;
        setHeld(null);
        setSaid("Put back.");
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  const used = slots.filter(Boolean).length;
  const dragged = drag ? byId.get(slots[drag.from] ?? "") : undefined;
  return (
    <section className="bags" aria-label="Bags">
      <DropRates odds={read.odds}>
        <span className="bags-count" aria-label={`${used} of ${slots.length} slots used`}>
          {used} / {slots.length}
        </span>
      </DropRates>
      {asked && firstFound < 0 && (
        <p className="search-nothing" role="status">
          Nothing in your bags matches “{asked}”.
        </p>
      )}
      <div
        className="bag-grid kit-well"
        role="group"
        aria-label="Bag slots"
        style={{ gridTemplateColumns: `repeat(${BAG_COLUMNS}, minmax(0, 1fr))` }}
      >
        {slots.map((id, index) => {
          const item = id ? byId.get(id) : undefined;
          const button = (
            <button
              key={index}
              ref={(element) => {
                buttons.current[index] = element;
              }}
              type="button"
              className={[
                "bag-slot kit-slot",
                item ? `rarity-${item.rarity}` : "empty",
                item && asked && !isFound(id) ? "unmatched" : "",
                held === index || drag?.from === index ? "lifted" : "",
                over === index && drag && drag.from !== index ? "drop-target" : "",
                held !== null && held !== index && focused === index ? "drop-target" : "",
              ]
                .filter(Boolean)
                .join(" ")}
              data-bag-slot={index}
              tabIndex={index === focused ? 0 : -1}
              aria-label={`Slot ${index + 1}: ${item ? describe(item) : "empty"}`}
              aria-pressed={item ? held === index : undefined}
              onFocus={() => setFocus(index)}
              onPointerDown={(event) => press(event, index)}
              onKeyDown={(event) => key(event, index)}
              onDragStart={(event) => event.preventDefault()}
            >
              {item && <ItemIcon item={item} />}
              {item?.count && item.count > 1 ? (
                <span className="bag-stack" aria-hidden="true">
                  {item.count}
                </span>
              ) : null}
            </button>
          );
          return item ? (
            <Hint
              key={index}
              className="kit-tooltip"
              text={
                <TooltipCard
                  title={<span className={`rarity-${item.rarity} item-name`}>{item.name}</span>}
                  description={kindAbout(item.kind)}
                  footer={`${rarityName(item.rarity)} ${kindName(item.kind).toLowerCase()}`}
                />
              }
            >
              {button}
            </Hint>
          ) : (
            button
          );
        })}
      </div>
      <p className="visually-hidden" role="status" aria-live="polite">
        {said}
      </p>
      {drag && dragged && (
        <div className="bag-drag-preview" style={{ left: drag.x, top: drag.y }} aria-hidden="true">
          <ItemIcon item={dragged} />
        </div>
      )}
    </section>
  );
}
