import { enterHub, leaveHub } from "../../runtime/hub";
import { diagnosticsVisible } from "../../runtime/diagnostics";
import {
  ask,
  enterProving,
  leaveProving,
  openMapEditor,
  provingLists,
  type ProvingState,
} from "../../state/proving";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { Button } from "../../ui/Button";
import { Act, Pick, Section } from "./parts";

const SPEEDS = [10, 25, 50, 100].map((value) => ({ value, label: `${value}%` }));

export function EnterButton({ state }: { state: ProvingState }) {
  // A hub world is left on the way in; a match is not left by accident.
  const inMatch = useStore(engine, (s) => Boolean(s?.networked && !s.hub));
  const inHub = useStore(engine, (s) => Boolean(s?.hub));
  return (
    <div className="admin-enter">
      <Button
        size="3"
        className="kit-ornate"
        disabled={state.networked && inMatch}
        onClick={() => enterProving(leaveHub, inHub ? enterHub : null)}
      >
        Enter the Proving Ground
      </Button>
      {inMatch && <p className="play-status">Not available during a match.</p>}
    </div>
  );
}

export function ZoneTab({ state }: { state: ProvingState }) {
  const lists = useStore(provingLists, (l) => l);
  return (
    <>
      {state.zone ? (
        <>
          <Section title={lists?.name ?? "Proving Ground"}>
            <div className="admin-grid two">
              <Act onClick={() => ask({ do: "reset" })}>Reset</Act>
              <Act danger onClick={leaveProving}>
                Leave
              </Act>
            </div>
          </Section>
          <Section title="Go to">
            <div className="admin-grid">
              {lists?.spots.map((spot) => (
                <Act key={spot.id} onClick={() => ask({ do: "spot", id: spot.id })}>
                  {spot.name}
                </Act>
              ))}
            </div>
            <Act
              pressed={state.placing === "player"}
              onClick={() =>
                ask({ do: "place", what: state.placing === "player" ? null : "player" })
              }
            >
              {state.placing === "player" ? "Click the floor" : "Teleport to a click"}
            </Act>
          </Section>
          <Section
            title="Time"
            aside={<span className="admin-aside">Tick {state.tick.toLocaleString("en-US")}</span>}
          >
            <div className="admin-grid two">
              <Act pressed={state.paused} onClick={() => ask({ do: "pause", on: !state.paused })}>
                {state.paused ? "Resume" : "Pause"}
              </Act>
              <Act disabled={!state.paused} onClick={() => ask({ do: "step" })}>
                Step one tick
              </Act>
            </div>
            <Pick
              label="Speed"
              options={SPEEDS}
              value={state.speed}
              onPick={(percent) => ask({ do: "speed", percent })}
            />
          </Section>
        </>
      ) : (
        <EnterButton state={state} />
      )}
    </>
  );
}

/** What needs no running engine: the map editor and diagnostics. */
export function Tools() {
  const diagnostics = useStore(diagnosticsVisible, (v) => v);
  return (
    <Section title="Tools">
      <div className="admin-grid two">
        <Act onClick={openMapEditor}>Map editor</Act>
        <Act pressed={diagnostics} onClick={() => diagnosticsVisible.set(!diagnostics)}>
          Diagnostics
        </Act>
      </div>
    </Section>
  );
}
