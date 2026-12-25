import { type CSSProperties, useEffect, useRef } from "react";
import type { ClassRow } from "../../generated/spells.js";
import {
  classById,
  classGroups,
  classLabel,
  isSelectable,
  resourceLine,
  roleLine,
} from "../../domain/classes";
import { chooseClass, classChoice, classSaveError, customClass } from "../../state/class-choice";
import { useStore } from "../../state/store";
import { classListAsked, guideClass, openClassChoice } from "../../state/windows";
import { Button } from "../../ui/Button";
import { ClassEmblem } from "../class-guide/ClassEmblem";
import "./class-select.css";

/** The class colour (a palette swatch, docs/classes/TEMPLATE.md) as a CSS
 * variable the class's name uses. */
function colourStyle(row: Pick<ClassRow, "colour">) {
  return { "--class-colour": `var(--pal-${row.colour})` } as CSSProperties;
}

/** The class chosen: in a custom lobby (`custom`), its own choice of a
 * class kept for custom matches when there is one (slice 4.1). */
export function useChosenClass(custom: boolean) {
  const chosen = useStore(classChoice, (c) => c);
  const forCustom = useStore(customClass, (c) => c);
  return (custom && forCustom) || chosen;
}

/** A class as every place shows it: its emblem, its name in its colour and
 * a line of detail. */
function ClassLabel({ row, detail }: { row: ClassRow; detail: string }) {
  return (
    <span className="class-label" style={colourStyle(row)}>
      <ClassEmblem row={row} className="class-label-emblem" />
      <span className="class-label-name">{classLabel(row)}</span>{" "}
      <span className="class-label-detail">{detail}</span>
    </span>
  );
}

/** The one place a class is chosen (ADRs 0097, 0192): the Character window's
 * dropdown, by role, each class with its emblem and resources; in a custom
 * lobby (`custom`) the test kit too. A class whose kit is not built yet is
 * listed and disabled. The choice is saved on this device and sent with the
 * next queue, lobby or challenge request; the server checks it. */
export function ClassSelect({ custom = false }: { custom?: boolean }) {
  const chosen = useChosenClass(custom);
  const saveError = useStore(classSaveError, (e) => e);
  const asked = useStore(classListAsked, (a) => a);
  const select = useRef<HTMLSelectElement>(null);
  // A Change button elsewhere opens the list at once.
  useEffect(() => {
    if (!asked) return;
    classListAsked.set(false);
    select.current?.focus();
    try {
      select.current?.showPicker?.();
    } catch {
      // Not from a click (a test, a script): the list has focus at least.
    }
  }, [asked]);
  const row = classById(chosen);
  return (
    <div className="class-choice">
      <select
        ref={select}
        className="class-select"
        aria-label="Class"
        value={chosen}
        onChange={(event) => {
          chooseClass(event.target.value, custom);
          guideClass.set(null);
        }}
      >
        {/* What the closed list shows, where the browser lets a page say. */}
        <button type="button">{row && <ClassLabel row={row} detail={roleLine(row)} />}</button>
        {classGroups(undefined, custom).map((group) => (
          <optgroup key={group.id} label={group.label}>
            {group.classes.map((entry) => {
              const open = isSelectable(entry, custom);
              return (
                <option key={entry.id} value={entry.id} disabled={!open}>
                  <ClassLabel row={entry} detail={open ? resourceLine(entry) : "In development"} />
                </option>
              );
            })}
          </optgroup>
        ))}
      </select>
      {saveError && (
        <p className="class-choice-error" role="status">
          {saveError}
        </p>
      )}
    </div>
  );
}

/** The class the player is about to play, with the way to change it in the
 * Character window; in a custom lobby (`custom`), the one that lobby plays. */
export function ClassLine({ custom = false }: { custom?: boolean }) {
  const row = classById(useChosenClass(custom));
  if (!row) return null;
  return (
    <div className="class-line kit-well" role="group" aria-label="Your class">
      <ClassLabel row={row} detail={roleLine(row)} />
      <Button
        className="kit-button"
        size="1"
        variant="soft"
        color="gray"
        aria-label="Change class"
        onClick={openClassChoice}
      >
        Change
      </Button>
    </div>
  );
}
