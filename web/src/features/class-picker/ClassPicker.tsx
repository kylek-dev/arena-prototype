import { useId, useRef, type CSSProperties, type KeyboardEvent } from "react";
import type { ClassRow } from "../../generated/spells.js";
import { classEmblem } from "../../domain/class-icons";
import { classById, classGroups, classLabel, isSelectable, roleLine } from "../../domain/classes";
import { chooseClass, classChoice, classSaveError, customClass } from "../../state/class-choice";
import { useStore } from "../../state/store";
import { ClassGuideButton } from "../class-guide/ClassGuide";
import { ClassEmblem } from "../class-guide/ClassEmblem";
import "./class-picker.css";

/** The class colour (a palette swatch, docs/classes/TEMPLATE.md) as a CSS
 * variable the entry's name, border and tint use. */
function colourStyle(row: Pick<ClassRow, "colour">) {
  return { "--class-colour": `var(--pal-${row.colour})` } as CSSProperties;
}

/** The chosen class's id: in a custom lobby (`custom`), its own choice of a
 * class kept for custom matches when there is one (slice 4.1). */
function useChosen(custom: boolean) {
  const chosen = useStore(classChoice, (c) => c);
  const forCustom = useStore(customClass, (c) => c);
  return (custom && forCustom) || chosen;
}

/** The class picker (ADR 0097): the roster classes by role, then in a
 * custom lobby (`custom`) the test kit, kept for custom matches (slice
 * 4.1), each name in its class colour with its role, resources and one
 * line on who it is, beside its emblem once prepared (ADR 0120). A class whose kit is not built yet is listed but "In
 * development" and cannot be chosen.
 *
 * One radio group (the ARIA radio pattern): Tab reaches the chosen class;
 * the arrow keys (and Home, End) move to the next class that can be chosen
 * and choose it, skipping those in development; a click chooses too. The
 * choice is saved on this device and sent with the next queue, lobby or
 * challenge request; the server checks it. */
export function ClassPicker({
  label = "Class",
  id,
  custom = false,
}: {
  label?: string;
  id?: string;
  custom?: boolean;
}) {
  const chosen = useChosen(custom);
  const saveError = useStore(classSaveError, (e) => e);
  const groups = classGroups(undefined, custom);
  const entries = groups.flatMap((group) => group.classes);
  const base = useId();
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const selectable = (row: ClassRow) => isSelectable(row, custom);
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    const choosable = entries.filter(selectable);
    if (choosable.length === 0) return;
    // From the focused entry (a click may have focused one in development).
    const from = (event.target as HTMLElement).dataset?.class ?? chosen;
    const at = entries.findIndex((row) => row.id === from);
    const after = (step: 1 | -1) => {
      for (let n = 1; n <= entries.length; n += 1) {
        const row = entries[(at + step * n + entries.length * n) % entries.length];
        if (selectable(row)) return row;
      }
      return choosable[0];
    };
    const row =
      event.key === "ArrowDown" || event.key === "ArrowRight"
        ? after(1)
        : event.key === "ArrowUp" || event.key === "ArrowLeft"
          ? after(-1)
          : event.key === "Home"
            ? choosable[0]
            : event.key === "End"
              ? choosable[choosable.length - 1]
              : null;
    if (!row) return;
    event.preventDefault();
    chooseClass(row.id, custom);
    buttons.current.get(row.id)?.focus();
  };
  return (
    <div className="class-picker stack" id={id}>
      <div className="class-picker-groups" role="radiogroup" aria-label={label} onKeyDown={move}>
        {groups.map((group) => (
          <div key={group.id} className="class-picker-group">
            <h3 className="class-picker-heading" id={`${base}-${group.id}`}>
              {group.label}
            </h3>
            <div className="class-picker-list">
              {group.classes.map((row) => {
                const choosable = selectable(row);
                const id = `${base}-${row.id}`;
                return (
                  <button
                    key={row.id}
                    ref={(element) => {
                      if (element) buttons.current.set(row.id, element);
                      else buttons.current.delete(row.id);
                    }}
                    type="button"
                    role="radio"
                    className={`class-picker-entry kit-button kit-choice${classEmblem(row) ? " has-emblem" : ""}`}
                    data-class={row.id}
                    aria-checked={row.id === chosen}
                    aria-disabled={choosable ? undefined : true}
                    aria-label={`${classLabel(row)}${choosable ? "" : ", in development"}`}
                    aria-describedby={`${id}-role ${id}-summary`}
                    tabIndex={row.id === chosen ? 0 : -1}
                    style={colourStyle(row)}
                    onClick={() => {
                      if (choosable) chooseClass(row.id, custom);
                    }}
                  >
                    <ClassEmblem row={row} className="class-picker-emblem" />
                    <span className="class-picker-title">
                      <span className="class-picker-name">{classLabel(row)}</span>
                      {!choosable && <span className="class-picker-status">In development</span>}
                    </span>
                    <span className="class-picker-role" id={`${id}-role`}>
                      {roleLine(row)}
                    </span>
                    <span className="class-picker-summary" id={`${id}-summary`}>
                      {row.summary}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </div>
      {/* The chosen class's guide (ADR 0124); the guide moves on to any
          other class, those in development included. */}
      <div className="class-picker-guide">
        <ClassGuideButton id={chosen} />
      </div>
      {saveError && (
        <p className="class-picker-error" role="status">
          {saveError}
        </p>
      )}
    </div>
  );
}

/** The chosen class in one line: its name in the class colour and its role
 * and resources (`Caster · Mana and Toxicity`); in a custom lobby
 * (`custom`), the class that lobby plays. */
export function ChosenClass({ custom = false }: { custom?: boolean }) {
  const chosen = useChosen(custom);
  const row = classById(chosen);
  if (!row) return null;
  return (
    <span className="class-chosen" style={colourStyle(row)}>
      <span className="class-picker-name">{classLabel(row)}</span>
      <span className="class-picker-role">{roleLine(row)}</span>
    </span>
  );
}

/** A compact class choice for small places (the challenge prompt): a
 * native list by role, the classes in development listed but disabled,
 * and the chosen class's name in its colour. */
export function ClassSelect({ label = "Class" }: { label?: string }) {
  const chosen = useStore(classChoice, (c) => c);
  const row = classById(chosen);
  return (
    <label className="class-select" style={row ? colourStyle(row) : undefined}>
      <span className="class-select-label">{label}</span>
      <select
        aria-label={label}
        value={chosen}
        onChange={(event) => {
          chooseClass(event.target.value);
          // A list takes the keys while focused; once chosen, they go back
          // to the game (the focus policy restores it).
          event.currentTarget.blur();
        }}
      >
        {classGroups().map((group) => (
          <optgroup key={group.id} label={group.label}>
            {group.classes.map((entry) => (
              <option
                key={entry.id}
                value={entry.id}
                disabled={!isSelectable(entry)}
                style={colourStyle(entry)}
              >
                {classLabel(entry)}
                {isSelectable(entry) ? "" : " (in development)"}
              </option>
            ))}
          </optgroup>
        ))}
      </select>
    </label>
  );
}
