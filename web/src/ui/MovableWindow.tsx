import { useState, type ReactNode } from "react";
import { layout } from "../domain/layout/model";
import { useMovable } from "./useMovable";
import { useWindowSound } from "./useWindowSound";

export function MovableWindow({
  title,
  children,
  close,
  className = "",
  anchor = { x: 0.5, y: 0.03 },
  tabbed = false,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
  className?: string;
  /** Initial placement as fractions of the free space (see `layout`). */
  anchor?: { x: number; y: number };
  /** Its children put a tab row (`kit-tabs`) on its top edge. The row then
   * counts as part of the window, so it stays on the screen too. */
  tabbed?: boolean;
}) {
  const [value, setValue] = useState(() => layout(anchor.x, anchor.y));
  useWindowSound();
  const placement = useMovable(value, setValue, true);

  const content = (
    <>
      <div className="window-heading kit-header">
        <div
          className="window-grip"
          role="button"
          tabIndex={0}
          aria-label={`Move ${title}`}
          {...placement.dragProps}
        >
          <h2>{title}</h2>
        </div>
        <button type="button" className="kit-close" aria-label={`Close ${title}`} onClick={close}>
          ×
        </button>
      </div>
      {/* Only the body scrolls, inside the window's stone frame. */}
      <div className="window-body">{children}</div>
    </>
  );

  return (
    <aside
      ref={placement.ref}
      className={`${tabbed ? "movable-tabbed" : "movable-window kit-panel"} ${className}`}
      style={placement.style}
      aria-label={title}
      data-keyboard-owner="true"
    >
      {tabbed ? <div className="movable-window kit-panel kit-tabbed">{content}</div> : content}
    </aside>
  );
}
