import { type ReactNode, useId, useState } from "react";
import { oddsTable, type Odds } from "../../domain/rewards";

/** The published drop rates (ADRs 0090, 0192): one quiet line in the
 * Inventory, beside `children`, that opens onto the numbers. */
export function DropRates({ odds, children }: { odds: Odds; children?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div className="drop-rates">
      <div className="drop-rates-line">
        <button
          type="button"
          className="drop-rates-toggle"
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setOpen(!open)}
        >
          Drop rates
        </button>
        {children}
      </div>
      <div id={id} className="drop-rates-tables kit-well" hidden={!open}>
        {oddsTable(odds).map((group) => (
          <section key={group.title} aria-label={group.title}>
            <h4>{group.title}</h4>
            <dl>
              {group.rows.map((row) => (
                <div key={row.name} className={row.rarity && `rarity-${row.rarity}`}>
                  <dt>{row.name}</dt>
                  <dd>{row.value}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
        <p>Items are cosmetic. Duplicates become Materials.</p>
      </div>
    </div>
  );
}
