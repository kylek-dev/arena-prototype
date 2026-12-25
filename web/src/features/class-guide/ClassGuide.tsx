import type { CSSProperties } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import { contextFor } from "../../domain/abilities/tooltip-template";
import { spellRow } from "../../domain/casting";
import { classEmblem, passivesOf } from "../../domain/class-icons";
import {
  classLabel,
  GUIDE_LISTS,
  GUIDE_STEPS,
  guideNotice,
  kitOf,
  roleLine,
} from "../../domain/classes";
import type { ClassRow } from "../../generated/spells.js";
import { markNumbers } from "../../ui/Tooltip";
import { SpellTooltip } from "../abilities/SpellDetails";
import { SpellIcon } from "../abilities/SpellIcon";
import { ClassEmblem } from "./ClassEmblem";
import "./class-guide.css";

/** The class colour (a palette swatch) as the variable the guide's name
 * reads. */
function colourStyle(row: Pick<ClassRow, "colour">) {
  return { "--class-colour": `var(--pal-${row.colour})` } as CSSProperties;
}

/** One class's guide (ADR 0124), from the class table alone: its emblem
 * (once prepared) and its name in the class colour, who it is, its role
 * and resource, how to play, strengths, weaknesses and how to beat it,
 * then every ability of its kit with its icon and its tooltip filled at the
 * class's own pool, and its passives with their icons and what they do.
 * Parts a class in development has not written yet are left out. Without its
 * `heading` where the class is named already. Pure, so tests render it with
 * any row. */
export function ClassGuide({ row, heading = true }: { row: ClassRow; heading?: boolean }) {
  const guide = row.guide;
  const notice = guideNotice(row);
  const steps = GUIDE_STEPS.filter((step) => guide[step.key].trim() !== "");
  const kit = kitOf(row.id);
  const context = contextFor(row.id);
  const passives = passivesOf(row);
  const emblem = classEmblem(row) !== undefined;
  return (
    <article
      className="class-guide"
      aria-label={`${classLabel(row)} guide`}
      style={colourStyle(row)}
    >
      {heading && (
        <header className={`class-guide-header${emblem ? " has-emblem" : ""}`}>
          <ClassEmblem row={row} className="class-guide-emblem" />
          <h3 className="class-guide-name">{classLabel(row)}</h3>
          {!row.playable && <span className="class-guide-status">In development</span>}
          <p className="class-guide-role-line">{roleLine(row)}</p>
        </header>
      )}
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
                <div>
                  <span className="class-guide-passive-name">{passive.name}</span>
                  {passive.text && (
                    <p className="class-guide-passive-text">{markNumbers(passive.text)}</p>
                  )}
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
    </article>
  );
}
