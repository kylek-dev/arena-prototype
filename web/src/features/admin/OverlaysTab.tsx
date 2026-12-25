import { ownKit } from "../../domain/classes";
import { SPELLS } from "../../domain/abilities/catalog";
import { ask, type FloorDetail, type Layer, type ProvingState } from "../../state/proving";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { Check } from "../settings/controls";
import { type Fact, Facts, metres, Pick, Section } from "./parts";

const EVERYWHERE: { id: Layer; label: string }[] = [
  { id: "spell", label: "Spell range and shape" },
  { id: "facing", label: "Facing and melee reach" },
  { id: "bodies", label: "Hit bodies" },
  { id: "sight", label: "Line of sight and distance" },
  { id: "velocity", label: "Movement" },
  { id: "collision", label: "Collision" },
];
const ZONE: { id: Layer; label: string }[] = [{ id: "backs", label: "Unit fronts and backs" }];

const DETAIL: { value: FloorDetail; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "basic", label: "Basic" },
  { value: "full", label: "Full" },
];

export function OverlaysTab({ state }: { state: ProvingState }) {
  const playerClass = useStore(engine, (s) => s?.playerClass);
  const layers = state.zone ? [...EVERYWHERE, ...ZONE] : EVERYWHERE;
  const spells = [...ownKit({ playerClass })]
    .map((id) => ({ id, name: SPELLS[id].name }))
    .sort((a, b) => a.name.localeCompare(b.name));
  const { spell } = state;
  if (!state.allowed) return <p className="play-status">Not available during a match.</p>;
  const facts: Fact[] = spell
    ? [
        ["Range", spell.range ? `${metres(spell.range)} m` : "Self"],
        ...(spell.minRange ? [["Minimum", `${metres(spell.minRange)} m`] as Fact] : []),
        ["Shape", spell.shape ?? "Single target"],
        ["Reaches", spell.reaches],
        ["Cast now", spell.refused ?? "Yes"],
      ]
    : [];
  return (
    <>
      <Section title="Draw on the floor">
        <div className="admin-checks">
          {layers.map(({ id, label }) => (
            <Check
              key={id}
              label={label}
              checked={state.layers[id]}
              onChange={(on) => ask({ do: "overlay", layer: id, on })}
            />
          ))}
        </div>
      </Section>
      {state.zone && (
        <Section title="Floor">
          <Pick
            label="Detail"
            options={DETAIL}
            value={state.floor}
            onPick={(detail) => ask({ do: "floor", detail })}
          />
        </Section>
      )}
      <Section title="Spell">
        <select
          aria-label="Spell"
          value={state.shape ?? ""}
          onChange={(event) =>
            ask(
              { do: "shape", spell: event.target.value || null },
              { do: "overlay", layer: "spell", on: true },
            )
          }
        >
          <option value="">
            {state.shape || !spell ? "Follow casts" : `Follow casts: ${spell.name}`}
          </option>
          {spells.map(({ id, name }) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
        </select>
        {spell && <Facts label={spell.name} facts={facts} />}
      </Section>
    </>
  );
}
