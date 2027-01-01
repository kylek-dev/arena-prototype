import * as Tooltip from "@radix-ui/react-tooltip";
import {
  createContext,
  useContext,
  useEffect,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";

const Suppressed = createContext(false);

// A tooltip shows at once and always tells what the mouse is over (the user,
// 2027-01-01). Radix keeps one open while the mouse crosses towards its
// content, which held the last spell's over its neighbors: none of ours has
// anything to click, so that is off.

export function TooltipProvider({
  children,
  disabled = false,
  delayDuration = 0,
}: {
  children: ReactNode;
  disabled?: boolean;
  delayDuration?: number;
}) {
  return (
    <Suppressed.Provider value={disabled}>
      <Tooltip.Provider delayDuration={delayDuration} disableHoverableContent>
        {children}
      </Tooltip.Provider>
    </Suppressed.Provider>
  );
}

// The child must forward its ref and event props (a native button works directly).
// Content is descriptive, not interactive; use a popover for links or controls.
export function Hint({
  children,
  text,
  side = "top",
  className = "kit-tooltip",
}: {
  children: ReactElement;
  text: ReactNode;
  side?: Tooltip.TooltipContentProps["side"];
  /** This tooltip's look: the kit's stone (`kit-tooltip`, styles/kit.css). */
  className?: string;
}) {
  // A control whose label says it all has no text, and shows no tooltip.
  const disabled = useContext(Suppressed) || !text;
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (disabled) setOpen(false);
  }, [disabled]);
  return (
    <Tooltip.Root open={!disabled && open} onOpenChange={(next) => setOpen(!disabled && next)}>
      <Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
      <Tooltip.Portal container={document.getElementById("overlay-theme") ?? undefined}>
        <Tooltip.Content
          className={`tooltip ${className}`.trim()}
          side={side}
          sideOffset={8}
          collisionPadding={12}
        >
          {text}
          <Tooltip.Arrow className="tooltip-arrow" />
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/** A fact's colour (the user's request of 2026-12-15): a cost in its
 * resource's, a school in its school's. */
export type FactTone = { resource: string } | { school: string };
export type TooltipFact = { label: string; value: ReactNode; tone?: FactTone };

/** `text` with its numbers (amounts, times, distances, percentages)
 * marked, so they stand out of the description. */
export function markNumbers(text: string): ReactNode {
  // Whole numbers only (not a digit inside a word such as "1v1"), with
  // their unit but never the sentence's comma or full stop after them.
  const parts = text.split(/((?<![\w.,])\d+(?:[,.]\d+)*(?:\s?(?:%|ms|s|m|yd)(?![\w]))?(?![\w]))/);
  if (parts.length === 1) return text;
  return parts.map((part, i) =>
    i % 2 ? (
      <span key={i} className="tooltip-number">
        {part}
      </span>
    ) : (
      part
    ),
  );
}

export function TooltipCard({
  title,
  icon,
  shortcut,
  description,
  facts,
  status,
  ready,
  footer,
  variant,
  school,
}: {
  /** "spell": facts as label and value rows (ADR 0121). */
  variant?: "spell";
  title: ReactNode;
  /** The spell's or aura's icon, beside the title. */
  icon?: ReactNode;
  shortcut?: ReactNode;
  description?: ReactNode;
  facts?: readonly TooltipFact[];
  status?: ReactNode;
  /** Whether `status` says it can be used now (its colour). */
  ready?: boolean;
  footer?: ReactNode;
  /** The school that tints the heading. */
  school?: string;
}) {
  return (
    <div
      className={variant ? `tooltip-card ${variant}-tooltip` : "tooltip-card"}
      data-school={school?.toLowerCase()}
    >
      <div className="tooltip-heading">
        {icon && (
          <span className="tooltip-icon" aria-hidden="true">
            {icon}
          </span>
        )}
        <strong>{title}</strong>
        {shortcut && <span className="tooltip-shortcut">{shortcut}</span>}
      </div>
      {facts && facts.length > 0 && (
        <dl className="tooltip-facts">
          {facts.map(({ label, value, tone }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd
                data-resource={tone && "resource" in tone ? tone.resource : undefined}
                data-school={tone && "school" in tone ? tone.school.toLowerCase() : undefined}
              >
                {value}
              </dd>
            </div>
          ))}
        </dl>
      )}
      {description && (
        <p className="tooltip-description">
          {typeof description === "string" ? markNumbers(description) : description}
        </p>
      )}
      {status && (
        <p className="tooltip-status" data-ready={ready === undefined ? undefined : String(ready)}>
          {status}
        </p>
      )}
      {footer && <p className="tooltip-footer">{footer}</p>}
    </div>
  );
}
