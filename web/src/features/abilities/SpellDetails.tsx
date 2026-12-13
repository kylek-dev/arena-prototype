import type { ReactNode } from "react";
import type { SpellSnapshot, Snapshot } from "../../bridge/snapshot";
import type { AbilityId } from "../../domain/action-bars/model";
import { availability } from "../../domain/abilities/catalog";
import {
  contextFor,
  type SpellFact,
  spellDescription,
  spellFacts,
  type TooltipContext,
} from "../../domain/abilities/tooltip-template";
import { type SpellRow, spellRow } from "../../domain/casting";
import { resourceLabel } from "../../domain/classes";
import { formatAmount } from "../../domain/numbers";
import { TooltipCard } from "../../ui/Tooltip";

/** The facts as the player casts the spell now: a buff of theirs that
 * changes it (ADR 0114) shows its live cost, cast time and cooldown from
 * the engine; otherwise the data's. */
function liveFacts(spell: SpellRow, spec: SpellSnapshot | undefined): SpellFact[] {
  const facts = spellFacts(spell);
  if (!spec?.modified) return facts;
  return facts.map((fact) => {
    if (fact.label === "Cost" && spell.cost > 0 && spell.resource !== "None")
      return { ...fact, value: `${formatAmount(spec.cost)} ${resourceLabel(spell.resource)}` };
    if (fact.label === "Cast" && !spell.channel && !spell.passive)
      return { ...fact, value: spec.castTime > 0 ? `${spec.castTime} s` : "Instant" };
    if (fact.label === "Cooldown" && spell.charges === undefined)
      return { ...fact, value: spec.maxCooldown > 0 ? `${spec.maxCooldown} s` : "None" };
    return fact;
  });
}

/** A spell's tooltip from its data (ADR 0121): name, description, the
 * facts block, its status and a footer. Pure, so tests render it with
 * fixture rows. */
export function SpellTooltip({
  spell,
  context,
  facts = spellFacts(spell),
  shortcut,
  status,
  footer,
}: {
  spell: SpellRow;
  context: TooltipContext;
  facts?: readonly SpellFact[];
  shortcut?: ReactNode;
  status?: ReactNode;
  footer?: ReactNode;
}) {
  return (
    <TooltipCard
      variant="spell"
      title={spell.name}
      shortcut={shortcut}
      description={spellDescription(spell, context)}
      facts={facts}
      status={status}
      footer={footer}
    />
  );
}

// Shared by spellbook and slotted spells: the text and facts come from the
// data, read at the player's own class's pool; the status from the engine.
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
  const spell = spellRow(ability);
  return (
    <SpellTooltip
      spell={spell}
      context={contextFor(state?.playerClass ?? spell.class)}
      facts={liveFacts(spell, state?.spells?.[ability])}
      shortcut={shortcut}
      status={availability(state, ability)}
      footer={instruction}
    />
  );
}
