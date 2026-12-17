import { memo, useLayoutEffect, useMemo, useRef } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import {
  LOG_CATEGORIES,
  type LogCategory,
  type LogLine,
  type LogScope,
  passes,
} from "../../domain/combat-log";
import type { SpellKey } from "../../domain/casting";
import { label } from "../../domain/bindings/model";
import {
  combatLog,
  combatLogPanel,
  cycleLogHeight,
  setLogScope,
  toggleCombatLog,
  toggleLogCategory,
} from "../../runtime/combat-log";
import { useConfigSelector } from "../../state/config";
import { engine, interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { SpellIcon } from "../abilities/SpellIcon";
import "./combat-log.css";

const CATEGORY_LABELS: Record<Exclude<LogCategory, "deaths">, string> = {
  damage: "Damage",
  healing: "Healing",
  control: "Control",
  auras: "Auras",
};
const SCOPES: { scope: LogScope; label: string }[] = [
  { scope: "all", label: "All" },
  { scope: "me", label: "Me" },
  { scope: "target", label: "Target" },
];
const HEIGHT_LABELS = { short: "Short", medium: "Medium", tall: "Tall" } as const;
/** Most lines the panel draws, the newest; the log keeps more for the
 * recap. Enough to scroll back through a fight without drawing them all. */
export const LOG_RENDER_LIMIT = 200;

/** A line's leading icon: its spell's painted icon or symbol; none for a
 * line without a spell. Decorative: the text names the spell. */
export function LineIcon({ spell }: { spell: SpellKey | null }) {
  const meta = spell ? SPELLS[spell] : undefined;
  return (
    <span className="log-icon" aria-hidden="true">
      {meta && <SpellIcon spell={meta} />}
    </span>
  );
}

/** One line; a line never changes, so it draws once. */
export const LogLineItem = memo(function LogLineItem({
  line,
  prefix,
}: {
  line: LogLine;
  prefix?: string;
}) {
  return (
    <li className={`log-line ${line.category} ${line.tone}`} data-id={line.id}>
      <LineIcon spell={line.spell} />
      {prefix && <span className="log-time">{prefix}</span>}
      <span className="log-text">{line.text}</span>
    </li>
  );
});

/** The combat log panel (ADR 0123): the newest lines the reader may see,
 * newest at the bottom, with category and scope filters and three
 * heights. Its key opens and closes it; it hides while the layout, quick
 * binding, a key capture, the menu or settings take the screen. */
export function CombatLogPanel() {
  const panel = useStore(combatLogPanel, (p) => p);
  const lines = useStore(combatLog, (s) => s.lines);
  const spectating = useStore(engine, (s) => Boolean(s?.spectating));
  const target = useStore(engine, (s) => s?.selectedActor ?? null);
  const exclusive = useStore(
    interaction,
    (m) => m.layout || m.quick || !!m.capture || m.panel === "menu" || m.panel === "settings",
  );
  const key = useConfigSelector((c) => c.bindings.combatLog)?.find(Boolean) ?? null;
  const list = useRef<HTMLOListElement>(null);
  const pinned = useRef(true);
  const open = panel.open && !exclusive;
  // Filtered once per change of the log, the filter or the target, not
  // per render; only the newest lines are drawn.
  const shown = useMemo(() => {
    if (!open) return [];
    const view = { player: spectating ? null : 0, target };
    const kept = lines.filter((line) => passes(line, panel.filter, view));
    return kept.length > LOG_RENDER_LIMIT ? kept.slice(-LOG_RENDER_LIMIT) : kept;
  }, [open, lines, panel.filter, spectating, target]);
  // Stays at the newest line unless the reader scrolled up to read.
  useLayoutEffect(() => {
    const element = list.current;
    if (element && pinned.current) element.scrollTop = element.scrollHeight;
  });
  if (!open) return null;
  return (
    <section className={`combat-log-panel ${panel.height}`} aria-label="Combat log">
      <header className="combat-log-header">
        <h2 className="combat-log-title">Combat log</h2>
        <div className="combat-log-filters" role="group" aria-label="Show">
          {LOG_CATEGORIES.map((category) => (
            <button
              key={category}
              type="button"
              className="log-chip"
              aria-pressed={panel.filter.categories.has(category)}
              onClick={() => toggleLogCategory(category)}
            >
              {CATEGORY_LABELS[category]}
            </button>
          ))}
        </div>
        <div className="combat-log-filters" role="radiogroup" aria-label="Units">
          {SCOPES.map(({ scope, label: text }) => (
            <button
              key={scope}
              type="button"
              role="radio"
              className="log-chip"
              aria-checked={panel.filter.scope === scope}
              onClick={() => setLogScope(scope)}
            >
              {text}
            </button>
          ))}
        </div>
        <button
          type="button"
          className="log-chip"
          aria-label={`Height: ${HEIGHT_LABELS[panel.height]}`}
          onClick={cycleLogHeight}
        >
          {HEIGHT_LABELS[panel.height]}
        </button>
        <button
          type="button"
          className="log-chip"
          aria-label="Close combat log"
          title={key ? `Close (${label(key)})` : "Close"}
          onClick={toggleCombatLog}
        >
          Close
        </button>
      </header>
      <ol
        ref={list}
        className="combat-log-lines"
        aria-live="off"
        onScroll={(event) => {
          const element = event.currentTarget;
          pinned.current = element.scrollTop + element.clientHeight >= element.scrollHeight - 4;
        }}
      >
        {shown.length ? (
          shown.map((line) => <LogLineItem key={line.id} line={line} />)
        ) : (
          <li className="log-empty">Nothing yet.</li>
        )}
      </ol>
    </section>
  );
}
