import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button } from "../../ui/Button";

/** A titled block of the panel. */
export function Section({
  title,
  aside,
  children,
}: {
  title: string;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="admin-section" aria-label={title}>
      <header>
        <h3>{title}</h3>
        {aside}
      </header>
      {children}
    </section>
  );
}

/** One of a few: a named row of segments. `value` null lights none. */
export function Pick<T extends string | number | boolean | null>({
  label,
  options,
  value,
  onPick,
}: {
  label: string;
  options: readonly { value: T; label: string }[];
  value?: T;
  onPick: (value: T) => void;
}) {
  return (
    <div className="admin-row">
      <span>{label}</span>
      <div className="segmented kit-well" role="group" aria-label={label}>
        {options.map((option) => (
          <button
            key={option.label}
            type="button"
            className="kit-pick"
            aria-pressed={value === undefined ? undefined : option.value === value}
            onClick={() => onPick(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}

/** A button of the panel's grids; `pressed` for one that stays on. */
export function Act({
  children,
  pressed,
  disabled,
  danger,
  onClick,
}: {
  children: ReactNode;
  pressed?: boolean;
  disabled?: boolean;
  danger?: boolean;
  onClick: () => void;
}) {
  return (
    <Button
      size="2"
      variant="surface"
      color={danger ? "red" : "gray"}
      className="kit-choice"
      aria-pressed={pressed}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </Button>
  );
}

/** Copies `text()`, and says so for a moment. */
export function CopyButton({ text, label = "Copy" }: { text: () => string; label?: string }) {
  const [said, setSaid] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const say = (message: string) => {
    setSaid(message);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setSaid(""), 1_500);
  };
  return (
    <Act
      onClick={() => {
        navigator.clipboard.writeText(text()).then(
          () => say("Copied"),
          () => say("Copy failed"),
        );
      }}
    >
      {said || label}
    </Act>
  );
}

/** What was typed as a whole number: `12000`, `12,000` or `40%` of `max`;
 * null for anything else. */
export function typedValue(text: string, max: number): number | null {
  const match = /^(\d[\d,]*(?:\.\d+)?)\s*(%?)$/.exec(text.trim());
  if (!match) return null;
  const typed = Number(match[1].replaceAll(",", ""));
  const value = Math.round(match[2] ? (typed / 100) * max : typed);
  return Math.min(max, value);
}

/** A value to set: typed exactly, or by one of the quick shares. */
export function SetValue({
  label,
  value,
  max,
  shares,
  onSet,
}: {
  label: string;
  value: number;
  max: number;
  shares: readonly number[];
  onSet: (value: number) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const wrong = draft !== null && draft !== "" && typedValue(draft, max) === null;
  return (
    <div className="admin-row admin-set">
      <span>{label}</span>
      <input
        type="text"
        className="kit-field"
        aria-label={label}
        aria-invalid={wrong}
        autoComplete="off"
        value={draft ?? value.toLocaleString("en-US")}
        onFocus={(event) => {
          setDraft(String(value));
          event.target.select();
        }}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() => setDraft(null)}
        onKeyDown={(event) => {
          if (event.key !== "Enter") return;
          const typed = typedValue(event.currentTarget.value, max);
          if (typed === null) return;
          onSet(typed);
          event.currentTarget.blur();
        }}
      />
      <div className="segmented kit-well" role="group" aria-label={`${label} share`}>
        {shares.map((share) => (
          <button
            key={share}
            type="button"
            className="kit-pick"
            onClick={() => onSet(Math.round((share / 100) * max))}
          >
            {share}%
          </button>
        ))}
      </div>
    </div>
  );
}

export type Fact = [label: string, value: ReactNode];
/** Live values, two to a line. */
export function Facts({ label, facts }: { label: string; facts: Fact[] }) {
  return (
    <dl className="admin-facts" aria-label={label}>
      {facts.map(([term, value]) => (
        <div key={term}>
          <dt>{term}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

export const metres = (mm: number) => (mm / 1000).toFixed(2);
export const seconds = (value: number) => `${value.toFixed(1)} s`;
