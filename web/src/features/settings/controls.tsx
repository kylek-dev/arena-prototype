import { cloneElement, useId, type ReactElement, type ReactNode } from "react";

/** A titled group of settings, drawn as one recessed panel. */
export function Group({
  title,
  description,
  children,
}: {
  title: string;
  description?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="settings-group">
      <h4>{title}</h4>
      {description && <p className="settings-group-note">{description}</p>}
      <div className="settings-rows">{children}</div>
    </section>
  );
}

/** One setting: its name (and a note under it) on the left, its control
 * (a select, a slider, a field) on the right. The control is labelled by
 * the name and described by the note. */
export function Row({
  label,
  hint,
  value,
  children,
}: {
  label: ReactNode;
  hint?: ReactNode;
  /** The control's current value, shown beside it (a slider's). */
  value?: ReactNode;
  children: ReactElement<{ id?: string; "aria-describedby"?: string }>;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  return (
    <div className="setting-row">
      <div className="setting-text">
        <label htmlFor={id}>{label}</label>
        {hint && (
          <p className="setting-hint" id={hintId}>
            {hint}
          </p>
        )}
      </div>
      <div className="setting-control">
        {cloneElement(children, { id, "aria-describedby": hint ? hintId : undefined })}
        {/* The control states its own value; no live announcement. */}
        {value !== undefined && (
          <output htmlFor={id} aria-live="off">
            {value}
          </output>
        )}
      </div>
    </div>
  );
}

/** An on/off setting: a checkbox with its name, and a note under it. */
export function Check({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: ReactNode;
  hint?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="setting-row setting-check">
      <label>
        <input
          type="checkbox"
          checked={checked}
          disabled={disabled}
          aria-describedby={hint ? `${id}-hint` : undefined}
          onChange={(e) => onChange(e.target.checked)}
        />
        <span>{label}</span>
      </label>
      {hint && (
        <p className="setting-hint" id={`${id}-hint`}>
          {hint}
        </p>
      )}
    </div>
  );
}
