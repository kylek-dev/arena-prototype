import { useMemo } from "react";
import { deathsIn } from "../../domain/combat-log";
import { combatLog, logNames, openRecap } from "../../runtime/combat-log";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import "./combat-log.css";

/** The scoreboard's way back to every death of the match (ADR 0123): one
 * button a death the log holds, oldest first, opening its recap. */
export function DeathRecaps() {
  const deaths = useStore(combatLog, (s) => s.events);
  const names = useStore(logNames, (n) => n);
  const spectating = useStore(engine, (s) => Boolean(s?.spectating));
  const rate = useStore(engine, (s) => s?.tickRate ?? 30);
  // The round's clock starts as the gates open (ADR 0119).
  const preparation = useStore(engine, (s) => s?.preparationTicks ?? 0);
  const list = useMemo(() => deathsIn({ events: deaths, lines: [] }), [deaths]);
  if (!list.length) return null;
  return (
    <section className="death-recaps" aria-label="Death recaps">
      <h3 className="death-recaps-title">Death recaps</h3>
      <div className="death-recaps-list">
        {list.map((death) => {
          const who =
            !spectating && death.actor === 0 ? "You" : (names.get(death.actor) ?? "Someone");
          const seconds = Math.floor(Math.max(0, death.tick - preparation) / rate);
          const time = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
          return (
            <button
              key={death.id}
              type="button"
              className="log-chip"
              onClick={() => openRecap(death.id)}
            >
              {who} · {time}
            </button>
          );
        })}
      </div>
    </section>
  );
}
