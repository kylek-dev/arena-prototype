import { formatAmount } from "../../domain/numbers";
import type { SummonUnit } from "../../domain/units/tags";
import { interactUnit } from "../../runtime/commands";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { FramePart } from "./FramePart";
import "./pet-frames.css";

/** The player's own summons, its companion first (ADR 0111). */
export function ownSummons(summons: readonly SummonUnit[] | undefined): SummonUnit[] {
  return (summons ?? [])
    .filter((unit) => unit.owner === 0)
    .sort((a, b) => Number(b.companion) - Number(a.companion) || a.actor - b.actor);
}

/** What a pet's row says of it: its order, or how long a killed
 * companion has before it regrows. */
export function petStatus(unit: SummonUnit): string {
  if (unit.regrowMs > 0) return `Regrows in ${Math.ceil(unit.regrowMs / 1000)} s`;
  return unit.order;
}

/** The pet frame (ADR 0111): under the player's frame, one row a summon
 * the player owns, its companion first, each with its name, its order and
 * its health on the frames' bar; a click targets it. Nothing without
 * summons. */
export function PetFrames() {
  const summons = useStore(engine, (s) => (s && !s.spectating ? s.summons : undefined));
  const selected = useStore(engine, (s) => s?.selectedActor ?? null);
  const own = ownSummons(summons);
  if (!own.length) return null;
  return (
    <FramePart part="pets">
      <div className="pet-frames" aria-label="Your summons">
        {own.map((unit) => {
          const waiting = unit.regrowMs > 0;
          const health = Math.min(100, Math.max(0, (unit.health / unit.maxHealth) * 100));
          return (
            <button
              key={unit.tag}
              type="button"
              className={`pet-frame kit-plate${unit.companion ? " companion" : ""}${waiting ? " waiting" : ""}`}
              aria-pressed={selected === unit.actor}
              aria-label={`${unit.name}, ${petStatus(unit)}, health ${formatAmount(unit.health)}/${formatAmount(unit.maxHealth)}`}
              disabled={waiting}
              onClick={() => interactUnit(unit.tag, "target")}
            >
              <span className="pet-heading">
                <strong>{unit.name}</strong>
                <span className="pet-order">{petStatus(unit)}</span>
              </span>
              <span className="health-track" aria-hidden="true">
                <span className="health-fill" style={{ width: `${health}%` }} />
              </span>
            </button>
          );
        })}
      </div>
    </FramePart>
  );
}

/** The pet frame's place in the layout editor: one sample row. */
export function PetSample() {
  return (
    <FramePart part="pets" className="pet-sample">
      <div className="pet-frames">
        <div className="pet-frame kit-plate">
          <span className="pet-heading">
            <strong>Summon</strong>
            <span className="pet-order">Attack</span>
          </span>
          <span className="health-track">
            <span className="health-fill" style={{ width: "80%" }} />
          </span>
        </div>
      </div>
    </FramePart>
  );
}
