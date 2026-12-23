import { Button } from "@radix-ui/themes";
import type { CSSProperties } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import { contextFor } from "../../domain/abilities/tooltip-template";
import { spellRow } from "../../domain/casting";
import { classEmblem, passivesOf } from "../../domain/class-icons";
import {
  classById,
  classGroups,
  classLabel,
  GUIDE_LISTS,
  GUIDE_STEPS,
  guideNotice,
  hasGuide,
  kitOf,
  roleLine,
  stepGuideClass,
} from "../../domain/classes";
import type { ClassRow } from "../../generated/spells.js";
import { useStore } from "../../state/store";
import { classGuide, closeClassGuide, openClassGuide } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { SpellTooltip } from "../abilities/SpellDetails";
import { SpellIcon } from "../abilities/SpellIcon";
import { ClassEmblem } from "./ClassEmblem";
import "./class-guide.css";

/** The class colour (a palette swatch) as the variable the guide's name and
 * its window's full border read. */
function colourStyle(row: Pick<ClassRow, "colour">) {
  return { "--class-colour": `var(--pal-${row.colour})` } as CSSProperties;
}

/** One class's guide (ADR 0124), from the class table alone: its emblem
 * (once prepared) and its name in the class colour, who it is, its role
 * and resource, how to play, strengths, weaknesses and how to beat it,
 * then every ability of its kit with its icon and its tooltip filled at the
 * class's own pool, and its passives with their icons. Parts a class in
 * development has not written yet are left out. Pure, so tests render it
 * with any row. */
export function ClassGuide({ row }: { row: ClassRow }) {
  const guide = row.guide;
  const notice = guideNotice(row);
  const steps = GUIDE_STEPS.filter((step) => guide[step.key].trim() !== "");
  const kit = kitOf(row.id);
  const context = contextFor(row.id);
  const headingId = `class-guide-${row.id}`;
  const passives = passivesOf(row);
  const emblem = classEmblem(row) !== undefined;
  return (
    <article className="class-guide" aria-labelledby={headingId} style={colourStyle(row)}>
      <header className={`class-guide-header${emblem ? " has-emblem" : ""}`}>
        <ClassEmblem row={row} className="class-guide-emblem" />
        <h3 className="class-guide-name" id={headingId}>
          {classLabel(row)}
        </h3>
        {!row.playable && <span className="class-guide-status">In development</span>}
        <p className="class-guide-role-line">{roleLine(row)}</p>
      </header>
      <p className="class-guide-summary">{row.summary}</p>
      {notice && <p className="class-guide-notice">{notice}</p>}
      {guide.role && (
        <section className="class-guide-section" aria-label="Role">
          <h4>Role</h4>
          <p>{guide.role}</p>
        </section>
      )}
      {guide.resource && (
        <section className="class-guide-section" aria-label="Resource">
          <h4>Resource</h4>
          <p>{guide.resource}</p>
        </section>
      )}
      {steps.length > 0 && (
        <section className="class-guide-section" aria-label="How to play">
          <h4>How to play</h4>
          <dl className="class-guide-steps">
            {steps.map((step) => (
              <div key={step.key}>
                <dt>{step.label}</dt>
                <dd>{guide[step.key]}</dd>
              </div>
            ))}
          </dl>
        </section>
      )}
      {GUIDE_LISTS.map(
        (list) =>
          guide[list.key].length > 0 && (
            <section key={list.key} className="class-guide-section" aria-label={list.label}>
              <h4>{list.label}</h4>
              <ul className="class-guide-points">
                {guide[list.key].map((point) => (
                  <li key={point}>{point}</li>
                ))}
              </ul>
            </section>
          ),
      )}
      <section className="class-guide-section" aria-label="Abilities">
        <h4>Abilities</h4>
        {kit.length === 0 ? (
          <p className="class-guide-empty">Its abilities arrive with its kit.</p>
        ) : (
          <ol className="class-guide-abilities">
            {kit.map((key) => (
              <li key={key} className="class-guide-ability" data-spell={key}>
                <span className="class-guide-icon" aria-hidden="true">
                  <SpellIcon spell={SPELLS[key]} />
                </span>
                <SpellTooltip spell={spellRow(key)} context={context} icon={false} />
              </li>
            ))}
          </ol>
        )}
      </section>
      {passives.length > 0 && (
        <section className="class-guide-section" aria-label="Passives">
          <h4>Passives</h4>
          <ul className="class-guide-passives">
            {passives.map((passive) => (
              <li key={passive.id} className="class-guide-passive" data-passive={passive.id}>
                <span className="class-guide-icon" aria-hidden="true">
                  <SpellIcon spell={passive} />
                </span>
                <span className="class-guide-passive-name">{passive.name}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </article>
  );
}

/** The way between classes: the previous and next class in the picker's
 * order and a list of every class the guide has, by role. */
function GuideNavigation({ id }: { id: string }) {
  const go = (next: string | undefined) => {
    if (next) openClassGuide(next);
  };
  return (
    <nav className="class-guide-nav" aria-label="Classes">
      <Button
        size="1"
        variant="soft"
        color="gray"
        aria-label="Previous class"
        onClick={() => go(stepGuideClass(id, -1))}
      >
        ‹ Previous
      </Button>
      <select
        className="class-guide-select"
        aria-label="Class"
        value={id}
        onChange={(event) => {
          go(event.target.value);
          // A list takes the keys while focused; once chosen, they go back
          // to the game.
          event.currentTarget.blur();
        }}
      >
        {classGroups(undefined, true).map((group) => (
          <optgroup key={group.id} label={group.label}>
            {group.classes.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {classLabel(entry)}
                {entry.playable ? "" : " (in development)"}
              </option>
            ))}
          </optgroup>
        ))}
      </select>
      <Button
        size="1"
        variant="soft"
        color="gray"
        aria-label="Next class"
        onClick={() => go(stepGuideClass(id, 1))}
      >
        Next ›
      </Button>
    </nav>
  );
}

/** The class guide window (ADR 0124) in the dock: opened from the class
 * picker, the spellbook and a unit's menu, closed with its button or
 * Escape. Its border takes the class colour all round. A test fixture is
 * never shown (ADR 0099). */
export function ClassGuideWindow() {
  const id = useStore(classGuide, (g) => g);
  const row = classById(id);
  if (!id || !row || !hasGuide(id)) return null;
  return (
    <DockWindow
      title="Class guide"
      keyboardOwner={false}
      close={closeClassGuide}
      className="class-guide-window"
      style={colourStyle(row)}
      footer={<GuideNavigation id={row.id} />}
    >
      <ClassGuide row={row} />
    </DockWindow>
  );
}

/** A button that opens the guide on class `id` (the picker, the spellbook). */
export function ClassGuideButton({
  id,
  label,
  className,
}: {
  id: string;
  label?: string;
  className?: string;
}) {
  const row = classById(id);
  if (!row || !hasGuide(id)) return null;
  return (
    <Button
      size="1"
      variant="soft"
      color="gray"
      className={className}
      onClick={() => openClassGuide(id)}
    >
      {label ?? `${classLabel(row)} guide`}
    </Button>
  );
}
