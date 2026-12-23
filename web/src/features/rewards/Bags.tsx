import { Text } from "@radix-ui/themes";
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
import { ItemIcon } from "./ItemIcon";

/** Pixels a press must travel before it becomes a drag (the action bar's). */
const DRAG_THRESHOLD = 4;

type Drag = { from: number; x: number; y: number };

const describe = (item: Item) =>
  `${item.name}, ${rarityName(item.rarity).toLowerCase()} ${kindName(item.kind).toLowerCase()}`;

/** The slot under a point, from its `data-bag-slot`. */
function slotAt(x: number, y: number): number | null {
  const slot = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-bag-slot]");
  return slot ? Number(slot.dataset.bagSlot) : null;
}

/** The bags (ADR 0153): the physical items in a grid of square slots,
 * arranged like the action bars. Drag an item to another slot to move it,
 * onto an item to swap them; or from the keyboard, Enter picks an item up,
 * the arrow keys choose a slot, Enter puts it there and Escape puts it
 * back. The arrangement is kept per account in this browser. A search dims
 * what it does not find, so nothing leaves its place. */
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
    const move = (e: globalThis.PointerEvent) => {
      if (e.pointerId !== start.pointerId) return;
      if (!moved && Math.hypot(e.clientX - start.x, e.clientY - start.y) < DRAG_THRESHOLD) return;
      moved = true;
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
      <div className="bags-head">
        <Text size="1" color="gray">
          {used === 0
            ? "Dyes and banners you win land here."
            : "Drag to move or swap. Enter picks up and places."}
        </Text>
        <Text size="1" color="gray" className="bags-count">
          {used} / {slots.length}
        </Text>
      </div>
      {query.trim() && !items.some((item) => itemMatches(query, item)) && (
        <p className="search-nothing" role="status">
          Nothing in your bags matches “{query.trim()}”.
        </p>
      )}
      <div
        className="bag-grid kit-well"
        role="group"
        aria-label="Bag slots"
        style={{ gridTemplateColumns: `repeat(${BAG_COLUMNS}, var(--bag-slot-size))` }}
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
                item && !itemMatches(query, item) ? "unmatched" : "",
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
