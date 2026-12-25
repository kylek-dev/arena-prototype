import type { CSSProperties, ReactNode } from "react";
import { useWindowSound } from "./useWindowSound";
import "./dock.css";

/** One window in the dock: the same size as every other, a title bar with a
 * close button, a scrolling body and an optional footer (a tab bar, say). */
export function DockWindow({
  title,
  close,
  children,
  footer,
  className = "",
  keyboardOwner = true,
  style,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
  footer?: ReactNode;
  className?: string;
  /** Whether any focus inside keeps the keys from gameplay. The dock's
   * windows do not: their buttons and tabs leave the keys with the game,
   * and text fields take them by themselves (`isTextEntry`). */
  keyboardOwner?: boolean;
  /** Custom properties its look reads (the class guide's class colour). */
  style?: CSSProperties;
}) {
  useWindowSound();
  return (
    <section
      className={`dock-window kit-panel ${className}`}
      role="dialog"
      aria-modal="false"
      aria-label={title}
      data-keyboard-owner={keyboardOwner ? "true" : undefined}
      style={style}
    >
      <header className="dock-window-title kit-header">
        <h2>{title}</h2>
        <button
          type="button"
          className="dock-window-close kit-close"
          aria-label={`Close ${title}`}
          onClick={close}
        >
          ×
        </button>
      </header>
      <div className={`dock-window-body${footer ? " kit-above-divider" : ""}`}>{children}</div>
      {footer && <footer className="dock-window-footer kit-divided">{footer}</footer>}
    </section>
  );
}
