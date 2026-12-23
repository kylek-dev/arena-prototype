import {
  cloneElement,
  type CSSProperties,
  type InputHTMLAttributes,
  createContext,
  useContext,
  useId,
  type ReactElement,
  type ReactNode,
} from "react";
import { matches } from "../../domain/search";

/** What the settings window searches for: a group whose title has it shows
 * all its settings, any other only those whose name or note has it. */
export const SettingSearch = createContext("");
const asText = (node: ReactNode) => (typeof node === "string" ? node : "");
/** Whether the search leaves out a setting with this name and note. */
const useLeftOut = (label: ReactNode, hint: ReactNode) =>
  !matches(useContext(SettingSearch), asText(label), asText(hint));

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
  const query = useContext(SettingSearch);
  const group = (
    <section className="settings-group kit-well">
      <h4>{title}</h4>
      {description && <p className="settings-group-note">{description}</p>}
      <div className="settings-rows">{children}</div>
    </section>
  );
  return query && matches(query, title) ? (
    <SettingSearch.Provider value="">{group}</SettingSearch.Provider>
  ) : (
    group
  );
}

/** The stone kit's slider, for a range input: how far along it stands. */
function sliderLook({ type, min, max, value }: InputHTMLAttributes<HTMLInputElement>) {
  if (type !== "range") return {};
  const share = (Number(value) - Number(min)) / (Number(max) - Number(min) || 1);
  return { className: "kit-slider", style: { "--kit-share": share } as CSSProperties };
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
  children: ReactElement<InputHTMLAttributes<HTMLInputElement>>;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  if (useLeftOut(label, hint)) return null;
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
        {cloneElement(children, {
          id,
          "aria-describedby": hint ? hintId : undefined,
          ...sliderLook(children.props),
        })}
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
  if (useLeftOut(label, hint)) return null;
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
