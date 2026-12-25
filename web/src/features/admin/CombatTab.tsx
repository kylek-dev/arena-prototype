import { useEffect, useState } from "react";
import { classById, classLabel, resourceLabel } from "../../domain/classes";
import {
  count,
  EMPTY_METER,
  type Meter,
  type MeterKind,
  reading,
  startMeter,
} from "../../domain/meter";
import { combatLog, logNames } from "../../runtime/combat-log";
import type { ProvingState, UnitReport } from "../../state/proving";
import { engine } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { Act, CopyButton, type Fact, Facts, metres, seconds, Section } from "./parts";

const whole = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });

/** Kept while other tabs are open; the panel counts only while it is. */
const meter = createStore<Meter | null>(null);

function UnitState({ unit }: { unit: UnitReport }) {
  const row = classById(unit.class);
  const self = unit.actor === 0;
  const facts: Fact[] = [
    ["Health", `${whole.format(unit.health)} / ${whole.format(unit.maxHealth)}`],
    ...unit.resources.map((r): Fact => [resourceLabel(r.name), `${r.value} / ${r.max}`]),
    ["Combat", unit.combat ? seconds(unit.combat) : "Out"],
    ["Casting", unit.cast ? `${unit.cast.name}, ${seconds(unit.cast.seconds)}` : "—"],
    ["Global cooldown", unit.gcd ? seconds(unit.gcd) : "Ready"],
    ["Next swing", unit.swing ? seconds(unit.swing) : "Ready"],
    ["Position", `${metres(unit.x)}, ${metres(unit.z)}`],
    ["Facing", `${unit.facing.toFixed(1)}°`],
    ...(self
      ? []
      : ([
          ["Distance", `${unit.distance.toFixed(2)} m`],
          ["In sight", unit.sight ? "Yes" : "No"],
          ["In front", unit.faced ? "Yes" : "No"],
        ] satisfies Fact[])),
  ];
  const name = useStore(logNames, (names) => names.get(unit.actor));
  const title = unit.name ?? (self ? "You" : (name ?? (row ? classLabel(row) : "Unit")));
  return (
    <Section title={title}>
      <Facts label={title} facts={facts} />
      {unit.auras.length > 0 && (
        <ul className="admin-list" aria-label="Auras">
          {unit.auras.map((aura, index) => (
            <li key={index} className={aura.harmful ? "harmful" : undefined}>
              <span>{aura.name}</span>
              <span className="admin-dim">
                {aura.amount ? whole.format(aura.amount) : aura.kind}
              </span>
              <span className="admin-number">{seconds(aura.seconds)}</span>
            </li>
          ))}
        </ul>
      )}
      {unit.cooldowns.length > 0 && (
        <ul className="admin-list" aria-label="Cooldowns">
          {unit.cooldowns.map((cooldown) => (
            <li key={cooldown.name}>
              <span>{cooldown.name}</span>
              <span className="admin-dim">Cooldown</span>
              <span className="admin-number">{seconds(cooldown.seconds)}</span>
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}

function MeterSection() {
  const log = useStore(combatLog, (l) => l);
  const counted = useStore(meter, (m) => m);
  const rate = useStore(engine, (s) => s?.tickRate ?? 30);
  const [kind, setKind] = useState<MeterKind>("damage");
  useEffect(() => {
    const current = meter.get();
    const last = log.events.at(-1)?.id ?? 0;
    // A new session numbers its events afresh.
    if (current && last < current.seen) meter.set(count(EMPTY_METER, log.events));
    else meter.set(current ? count(current, log.events) : startMeter(log.events));
  }, [log]);
  const read = reading(counted ?? startMeter([]), 0, kind, rate);
  return (
    <Section
      title="Meter"
      aside={<Act onClick={() => meter.set(startMeter(log.events))}>Reset</Act>}
    >
      <div className="segmented kit-well admin-wide" role="group" aria-label="Meter">
        {(["damage", "healing"] as const).map((id) => (
          <button
            key={id}
            type="button"
            className="kit-pick"
            aria-pressed={kind === id}
            onClick={() => setKind(id)}
          >
            {id === "damage" ? "Damage" : "Healing"}
          </button>
        ))}
      </div>
      <Facts
        label="Totals"
        facts={[
          ["Per second", whole.format(read.perSecond)],
          ["Total", whole.format(read.total)],
          ["Time", seconds(read.seconds)],
        ]}
      />
      {read.rows.length > 0 && (
        <table className="admin-meter">
          <thead>
            <tr>
              <th scope="col">Ability</th>
              <th scope="col">Total</th>
              <th scope="col">Share</th>
              <th scope="col">Hits</th>
              <th scope="col">Crit</th>
            </tr>
          </thead>
          <tbody>
            {read.rows.map((row) => (
              <tr key={row.name}>
                <th scope="row">{row.name}</th>
                <td>{whole.format(row.amount)}</td>
                <td>{Math.round((row.amount / read.total) * 100)}%</td>
                <td>{row.hits}</td>
                <td>{row.hits ? Math.round((row.crits / row.hits) * 100) : 0}%</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Section>
  );
}

/** The last lines shown here; the copy has all the log holds. */
const LINES = 40;

function EventLog() {
  const lines = useStore(combatLog, (l) => l.lines);
  if (!lines.length) return null;
  return (
    <Section
      title="Events"
      aside={
        <CopyButton
          label="Copy all"
          text={() => lines.map((line) => `${line.tick}\t${line.text}`).join("\n")}
        />
      }
    >
      <ol className="admin-list admin-events">
        {lines
          .slice(-LINES)
          .reverse()
          .map((line) => (
            <li key={line.id}>
              <span className="admin-number">{line.tick}</span>
              <span>{line.text}</span>
            </li>
          ))}
      </ol>
    </Section>
  );
}

export function CombatTab({ state }: { state: ProvingState }) {
  return (
    <>
      {state.unit ? (
        <UnitState unit={state.unit} />
      ) : (
        <p className="play-status">
          {state.allowed
            ? "Select a unit to see its state."
            : "Unit state is not available during a match."}
        </p>
      )}
      <MeterSection />
      <EventLog />
    </>
  );
}
