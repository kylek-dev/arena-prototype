import { useState, type ReactNode } from "react";
import { Button, Heading } from "@radix-ui/themes";
import { layout } from "../domain/layout/model";
import { useMovable } from "./useMovable";

export function MovableWindow({
  title,
  children,
  close,
  className = "",
  anchor = { x: 0.5, y: 0.03 },
}: {
  title: string;
  children: ReactNode;
  close: () => void;
  className?: string;
  /** Initial placement as fractions of the free space (see `layout`). */
  anchor?: { x: number; y: number };
}) {
  const [value, setValue] = useState(() => layout(anchor.x, anchor.y));
  const placement = useMovable(value, setValue, true);

  return (
    <aside
      ref={placement.ref}
      className={`movable-window ${className}`}
      style={placement.style}
      aria-label={title}
      data-keyboard-owner="true"
    >
      <div className="window-heading">
        <div
          className="window-grip"
          role="button"
          tabIndex={0}
          aria-label={`Move ${title}`}
          {...placement.dragProps}
        >
          <Heading size="3">{title}</Heading>
        </div>
        <Button variant="ghost" color="gray" aria-label={`Close ${title}`} onClick={close}>
          ×
        </Button>
      </div>
      {/* Only the body scrolls, inside the window's stone frame. */}
      <div className="window-body">{children}</div>
    </aside>
  );
}
