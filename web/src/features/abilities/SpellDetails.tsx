import type { Snapshot } from "../../bridge/snapshot";
import type { AbilityId } from "../../domain/action-bars/model";
import { SPELLS, availability, spellSchool } from "../../domain/abilities/catalog";
import { TooltipCard } from "../../ui/Tooltip";
import { spellRow } from "../../domain/casting";
import { formatAmount } from "../../domain/numbers";

/** Spells whose power is healing (over time included). */
const HEALS: ReadonlySet<AbilityId> = new Set(["mend", "wellspring"]);

/** A cost with its resource's name from the data (`10 Mana`), or `None`. */
function costText(cost: number, resource: string) {
  return resource === "None" || cost === 0 ? "None" : `${formatAmount(cost)} ${resource}`;
}

/** An interrupt's lockout from the data, in seconds; 0 for other spells. */
function lockoutSeconds(ability: AbilityId) {
  const interrupt = spellRow(ability).effects.find((effect) => effect.type === "Interrupt");
  return interrupt?.type === "Interrupt" ? interrupt.lockoutMs / 1000 : 0;
}

// Shared by spellbook and slotted spells. Combat values only come from the engine.
export function SpellDetails({
  ability = "pulse",
  state,
  shortcut,
  instruction,
}: {
  ability?: AbilityId;
  state: Snapshot | null;
  shortcut?: string;
  instruction: string;
}) {
  const meta = SPELLS[ability];
  const spec = state?.spells?.[ability];
  const facts = state
    ? spec
      ? [
          ...(lockoutSeconds(ability) > 0
            ? [{ label: "Lockout", value: `${lockoutSeconds(ability)} s` }]
            : spec.power > 0
              ? [
                  {
                    label: HEALS.has(ability) ? "Heal" : "Damage",
                    value: formatAmount(spec.power),
                  },
                ]
              : []),
          // Its school (ADR 0107): what an interrupt of it locks.
          { label: "School", value: spellSchool(ability) },
          { label: "Cost", value: costText(spec.cost, spellRow(ability).resource) },
          { label: "Range", value: spec.range > 0 ? `${spec.range} m` : "Self" },
          { label: "Cast", value: spec.castTime > 0 ? `${spec.castTime} s` : "Instant" },
          { label: "Recharge", value: spec.maxCooldown > 0 ? `${spec.maxCooldown} s` : "None" },
        ]
      : ability === "pulse"
        ? [
            { label: "Damage", value: formatAmount(state.pulse.damage) },
            { label: "Range", value: `${state.pulse.range} m` },
            { label: "Recharge", value: `${state.pulse.cooldown} s` },
          ]
        : undefined
    : undefined;
  return (
    <TooltipCard
      title={meta.name}
      shortcut={shortcut}
      description={meta.description}
      facts={facts}
      status={availability(state, ability)}
      footer={instruction}
    />
  );
}
