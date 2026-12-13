import { Button } from "@radix-ui/themes";
import { SPELLS } from "../../domain/abilities/catalog";
import { label } from "../../domain/bindings/model";
import { RECAP_WINDOW_SECONDS } from "../../domain/combat-log";
import { formatAmount } from "../../domain/numbers";
import { closeRecap, shownRecap } from "../../runtime/combat-log";
import { useConfigSelector } from "../../state/config";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { actorGuideClass } from "../../domain/classes";
import { openClassGuide } from "../../state/windows";
import { LineIcon, LogLineItem } from "./CombatLogPanel";
import "./combat-log.css";

/** The death recap (ADR 0123): the seconds before a death, from the log
 * alone. Opens by itself when the player falls; its key reopens it, and the
 * scoreboard lists every death after the match. */
export function DeathRecap() {
  // Worked out once as it opens, not as the log grows.
  const recap = useStore(shownRecap, (r) => r);
  const spectating = useStore(engine, (s) => Boolean(s?.spectating));
  const key = useConfigSelector((c) => c.bindings.deathRecap)?.find(Boolean) ?? null;
  // The killer's class guide (ADR 0124): what beat you and how to beat it.
  const killerClass = useStore(engine, (s) =>
    recap?.killingBlow ? actorGuideClass(s, recap.killingBlow.actor) : null,
  );
  if (!recap) return null;
  const you = !spectating && recap.fallen === 0;
  return (
    <section
      className="death-recap"
      role="dialog"
      aria-modal="false"
      aria-labelledby="death-recap-title"
    >
      <header className="death-recap-header">
        <h2 id="death-recap-title" className="death-recap-title">
          {you ? "You died" : `${recap.name} died`}
        </h2>
        <p className="death-recap-meta">
          Last {recap.seconds < RECAP_WINDOW_SECONDS ? recap.seconds : RECAP_WINDOW_SECONDS} s
        </p>
      </header>
      {recap.killingBlow ? (
        <p className="death-recap-blow">
          <LineIcon spell={recap.killingBlow.spell} />
          <span>
            Killing blow: {recap.killingBlow.label} ({recap.killingBlow.by})
            {recap.killingBlow.amount !== null && ` for ${formatAmount(recap.killingBlow.amount)}`}
          </span>
          {killerClass && (
            <Button
              size="1"
              variant="soft"
              color="gray"
              className="death-recap-guide"
              onClick={() => openClassGuide(killerClass)}
            >
              Class guide
            </Button>
          )}
        </p>
      ) : (
        <p className="death-recap-blow">No killing blow was seen.</p>
      )}
      <dl className="death-recap-totals">
        <div>
          <dt>Damage taken</dt>
          <dd>{formatAmount(recap.damageTaken)}</dd>
        </div>
        <div>
          <dt>Absorbed</dt>
          <dd>{formatAmount(recap.absorbed)}</dd>
        </div>
        <div>
          <dt>Healing taken</dt>
          <dd>{formatAmount(recap.healingTaken)}</dd>
        </div>
      </dl>
      {recap.topSources.length > 0 && (
        <section className="death-recap-section" aria-label="Top damage">
          <h3>Top damage</h3>
          <ol className="death-recap-sources">
            {recap.topSources.map((source) => (
              <li key={`${source.actor}:${source.label}`} className="death-recap-source">
                <LineIcon spell={source.spell} />
                <span className="source-name">
                  {source.label} ({source.name}) · {source.hits}{" "}
                  {source.hits === 1 ? "hit" : "hits"}
                </span>
                <span className="source-amount">
                  {formatAmount(source.amount)} · {source.percent}%
                </span>
                <span className="source-bar" aria-hidden="true">
                  <span className="source-fill" style={{ width: `${source.percent}%` }} />
                </span>
              </li>
            ))}
          </ol>
        </section>
      )}
      {recap.controls.length > 0 && (
        <section className="death-recap-section" aria-label="Crowd control">
          <h3>Crowd control</h3>
          <ol className="death-recap-lines">
            {recap.controls.map((line) => (
              <LogLineItem key={line.id} line={line} />
            ))}
          </ol>
        </section>
      )}
      {recap.aurasCleared.length > 0 && (
        <section className="death-recap-section" aria-label="Cleared at death">
          <h3>Cleared at death</h3>
          <ul className="death-recap-auras">
            {recap.aurasCleared.map((aura, index) => (
              <li
                // Two casters' copies of one aura may both be cleared.
                key={`${aura.spell}:${aura.caster}:${index}`}
                className={`death-recap-aura ${aura.debuff ? "debuff" : "buff"}`}
              >
                <LineIcon spell={aura.spell} />
                <span>
                  {SPELLS[aura.spell]?.name ?? aura.spell} ({aura.caster}) · {aura.seconds} s left
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      <section className="death-recap-section" aria-label="Timeline">
        <h3>Timeline</h3>
        <ol className="death-recap-lines timeline">
          {recap.timeline.map(({ line, secondsBefore }) => (
            <LogLineItem key={line.id} line={line} prefix={`-${secondsBefore.toFixed(1)} s`} />
          ))}
        </ol>
      </section>
      <footer className="death-recap-footer">
        {key && <span className="death-recap-hint">{label(key)} reopens this recap</span>}
        <Button size="2" variant="soft" color="gray" onClick={closeRecap}>
          Dismiss
        </Button>
      </footer>
    </section>
  );
}
