import { useState } from "react";
import { classGroups, classLabel, resourceLabel } from "../../domain/classes";
import { input } from "../../runtime/commands";
import { chooseClass, classChoice } from "../../state/class-choice";
import {
  ask,
  type AuraChoice,
  provingLists,
  type Placing,
  type ProvingState,
  type Resource,
  type Switch,
  type Switches,
  type UnitDoes,
  type UnitLook,
} from "../../state/proving";
import { useStore } from "../../state/store";
import { Check } from "../settings/controls";
import { Act, CopyButton, Facts, metres, Pick, seconds, Section, SetValue } from "./parts";

const HEALTH = [1, 20, 50, 100];
const RESOURCES = [0, 50, 100];
const PACES = [50, 100, 200, 400].map((value) => ({ value, label: `${value}%` }));
const COMBAT = [
  { value: null, label: "By the rules" },
  { value: true, label: "In" },
  { value: false, label: "Out" },
];
const DOES: { value: UnitDoes; label: string }[] = [
  { value: "stand", label: "Stand" },
  { value: "strafe", label: "Strafe" },
  { value: "attack", label: "Attack" },
  { value: "cast", label: "Cast" },
];
const LOOKS: { value: UnitLook; label: string }[] = [
  { value: "keep", label: "Keep" },
  { value: "toward", label: "Face me" },
  { value: "away", label: "Face away" },
];
const PLACE: { what: Placing; label: string }[] = [
  { what: "dummy", label: "Dummy" },
  { what: "ally", label: "Ally" },
  { what: "strafer", label: "Strafer" },
  { what: "attacker", label: "Attacker" },
  { what: "caster", label: "Caster" },
];

function Cheats({
  actor,
  switches,
  shown,
}: {
  actor: number;
  switches: Switches;
  shown: { id: Switch; label: string }[];
}) {
  return (
    <div className="admin-checks">
      {shown.map(({ id, label }) => (
        <Check
          key={id}
          label={label}
          checked={switches[id]}
          onChange={(on) => ask({ do: "cheat", actor, switch: id, on })}
        />
      ))}
    </div>
  );
}

function Resources({ actor, resources }: { actor: number; resources: Resource[] }) {
  return resources.map((resource, index) => (
    <SetValue
      key={resource.name}
      label={resourceLabel(resource.name)}
      value={resource.value}
      max={resource.max}
      shares={RESOURCES}
      onSet={(value) => ask({ do: "resource", actor, index, value })}
    />
  ));
}

/** An aura of any class, put on `actor`. */
function Auras({ actor, caster }: { actor: number; caster: number }) {
  const auras = useStore(provingLists, (l) => l)?.auras;
  const [index, setIndex] = useState(0);
  if (!auras?.length) return null;
  const groups = new Map<string, { aura: AuraChoice; at: number }[]>();
  for (const [at, aura] of auras.entries())
    groups.set(aura.class, [...(groups.get(aura.class) ?? []), { aura, at }]);
  const names = new Map(
    classGroups().flatMap((group) => group.classes.map((row) => [row.id, classLabel(row)])),
  );
  const chosen = auras[index] ?? auras[0];
  return (
    <Section title="Auras">
      <select
        aria-label="Aura"
        value={index}
        onChange={(event) => setIndex(Number(event.target.value))}
      >
        {[...groups].map(([id, choices]) => (
          <optgroup key={id} label={names.get(id) ?? id}>
            {choices.map(({ aura, at }) => (
              <option key={at} value={at}>
                {`${aura.name}: ${aura.kind}, ${seconds(aura.seconds)}`}
              </option>
            ))}
          </optgroup>
        ))}
      </select>
      <div className="admin-grid two">
        <Act
          onClick={() =>
            ask({ do: "aura", actor, caster, spell: chosen.spell, effect: chosen.effect })
          }
        >
          Apply
        </Act>
        <Act onClick={() => ask({ do: "clearAuras", actor })}>Clear all</Act>
      </div>
    </Section>
  );
}

export function PlayerTab({ state }: { state: ProvingState }) {
  const { player } = state;
  const choice = useStore(classChoice, (id) => id);
  if (!player.switches) return null;
  const place = `x ${metres(player.x)}, z ${metres(player.z)}, facing ${player.facing.toFixed(1)}°`;
  return (
    <>
      <Section title="Position" aside={<CopyButton text={() => place} />}>
        <Facts
          label="Position"
          facts={[
            ["X", `${metres(player.x)} m`],
            ["Z", `${metres(player.z)} m`],
            ["Facing", `${player.facing.toFixed(1)}°`],
            ["Height", `${metres(player.height)} m`],
            ["Moving", `${player.speed.toFixed(1)} m/s`],
            ["Cursor", state.cursor ? state.cursor.map(metres).join(", ") : "—"],
          ]}
        />
      </Section>
      <Section title="Player">
        <div className="admin-row">
          <span>Class</span>
          <select
            aria-label="Class"
            value={choice}
            onChange={(event) => chooseClass(event.target.value)}
          >
            {classGroups().map((group) => (
              <optgroup key={group.id} label={group.label}>
                {group.classes
                  .filter((row) => row.playable)
                  .map((row) => (
                    <option key={row.id} value={row.id}>
                      {classLabel(row)}
                    </option>
                  ))}
              </optgroup>
            ))}
          </select>
        </div>
        <Cheats
          actor={0}
          switches={player.switches}
          shown={[
            { id: "unhurt", label: "Take no damage" },
            { id: "endless", label: "Unlimited resources" },
            { id: "ready", label: "No cooldowns" },
          ]}
        />
        <Pick
          label="Speed"
          options={PACES}
          value={player.switches.pace}
          onPick={(percent) => ask({ do: "pace", percent })}
        />
        <Pick
          label="Combat"
          options={COMBAT}
          value={player.switches.combat}
          onPick={(on) => ask({ do: "combat", actor: 0, on })}
        />
        <SetValue
          label="Health"
          value={player.health}
          max={player.maxHealth}
          shares={HEALTH}
          onSet={(value) => ask({ do: "health", actor: 0, value })}
        />
        <Resources actor={0} resources={player.resources} />
        <div className="admin-grid two">
          <Act onClick={() => ask({ do: "cooldowns", actor: 0 })}>Reset cooldowns</Act>
          <Act onClick={() => ask({ do: "refresh", actor: 0 })}>Restore</Act>
        </div>
      </Section>
      <Auras actor={0} caster={0} />
    </>
  );
}

export function UnitsTab({ state }: { state: ProvingState }) {
  const unit = state.unit?.does ? state.unit : null;
  const held = state.units.length > 0 && state.units.every((other) => other.held);
  return (
    <>
      <Section title="Place">
        <div className="admin-grid">
          {PLACE.map(({ what, label }) => (
            <Act
              key={what}
              pressed={state.placing === what}
              onClick={() => ask({ do: "place", what: state.placing === what ? null : what })}
            >
              {label}
            </Act>
          ))}
          <Act pressed={held} onClick={() => ask({ do: "freeze", on: !held })}>
            Freeze all
          </Act>
        </div>
      </Section>
      <Section title="Unit">
        <select
          aria-label="Unit"
          value={unit?.actor ?? ""}
          onChange={(event) => {
            input.selectActor = Number(event.target.value);
          }}
        >
          <option value="" disabled>
            Choose a unit, or click one
          </option>
          {state.units.map((other) => (
            <option key={other.actor} value={other.actor}>
              {other.name}
            </option>
          ))}
        </select>
        {unit?.switches && (
          <>
            <Pick
              label="Behavior"
              options={DOES}
              value={unit.does ?? "stand"}
              onPick={(does) => ask({ do: "does", actor: unit.actor, does })}
            />
            {(unit.does === "stand" || unit.does === "strafe") && (
              <Pick
                label="Facing"
                options={LOOKS}
                value={unit.look ?? "keep"}
                onPick={(look) => ask({ do: "look", actor: unit.actor, look })}
              />
            )}
            <Cheats
              actor={unit.actor}
              switches={unit.switches}
              shown={[
                { id: "held", label: "Frozen" },
                { id: "unhurt", label: "Take no damage" },
              ]}
            />
            <Pick
              label="Combat"
              options={COMBAT}
              value={unit.switches.combat}
              onPick={(on) => ask({ do: "combat", actor: unit.actor, on })}
            />
            <SetValue
              label="Health"
              value={unit.health}
              max={unit.maxHealth}
              shares={HEALTH}
              onSet={(value) => ask({ do: "health", actor: unit.actor, value })}
            />
            {unit.does !== "stand" && <Resources actor={unit.actor} resources={unit.resources} />}
            <div className="admin-grid two">
              <Act onClick={() => ask({ do: "refresh", actor: unit.actor })}>Restore</Act>
              <Act danger onClick={() => ask({ do: "remove", actor: unit.actor })}>
                Remove
              </Act>
            </div>
          </>
        )}
      </Section>
      {unit && <Auras actor={unit.actor} caster={0} />}
    </>
  );
}
