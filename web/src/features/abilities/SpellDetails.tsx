import type { ReactNode } from "react";
import type { SpellSnapshot, Snapshot } from "../../bridge/snapshot";
import type { AbilityId } from "../../domain/action-bars/model";
import { SPELLS, availability } from "../../domain/abilities/catalog";
import {
  castText,
  contextFor,
  type SpellFact,
  spellDescription,
  spellFacts,
  type TooltipContext,
} from "../../domain/abilities/tooltip-template";
import { type SpellRow, spellRow } from "../../domain/casting";
import { resourceLabel } from "../../domain/classes";
import { formatAmount } from "../../domain/numbers";
import { type TooltipFact, TooltipCard } from "../../ui/Tooltip";
import { SpellIcon } from "./SpellIcon";

/** The facts with their colours: the cost in its resource's (health for a
 * spell paid only in health), the school in its own. */
function toned(spell: SpellRow, facts: readonly SpellFact[]): TooltipFact[] {
  const resource =
    spell.cost > 0 && spell.resource !== "None"
      ? spell.resource
      : spell.spendAll
        ? spell.spendAll.resource
        : spell.healthCost
          ? "Health"
          : undefined;
  return facts.map((fact) =>
    fact.label === "Cost" && resource
      ? { ...fact, tone: { resource } }
      : fact.label === "School" && spell.school && spell.school !== "None"
        ? { ...fact, tone: { school: spell.school } }
        : fact,
  );
}

/** The facts as the player casts the spell now: its cast time with their
 * stat points (ADR 0168), and under a buff of theirs that changes it (ADR
 * 0114) its live cost and cooldown too, from the engine; otherwise the
 * data's. */
function liveFacts(spell: SpellRow, spec: SpellSnapshot | undefined): SpellFact[] {
  const facts = spellFacts(spell);
  if (!spec) return facts;
  return facts.map((fact) => {
    if (fact.label === "Cast" && !spell.channel && !spell.passive)
      return {
        ...fact,
        value: castText(spell, spec.castTime > 0 ? `${spec.castTime} s` : "Instant"),
      };
    if (!spec.modified) return fact;
    if (fact.label === "Cost" && spell.cost > 0 && spell.resource !== "None")
      return { ...fact, value: `${formatAmount(spec.cost)} ${resourceLabel(spell.resource)}` };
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
  icon = true,
}: {
  spell: SpellRow;
  context: TooltipContext;
  facts?: readonly SpellFact[];
  shortcut?: ReactNode;
  status?: ReactNode;
  footer?: ReactNode;
  /** Whether the card shows the icon (false where its row already does). */
  icon?: boolean;
}) {
  const meta = icon ? SPELLS[spell.id] : undefined;
  return (
    <TooltipCard
      variant="spell"
      title={spell.name}
      icon={meta ? <SpellIcon spell={meta} /> : undefined}
      school={spell.school && spell.school !== "None" ? spell.school : undefined}
      shortcut={shortcut}
      description={spellDescription(spell, context)}
      facts={toned(spell, facts)}
      status={status}
      ready={readiness(status)}
      footer={footer}
    />
  );
}

/** A status's badge: ready, or blocked; none for a moment's wait (the
 * global cooldown, a cast of the player's own), which every cast brings. */
function readiness(status: ReactNode): boolean | undefined {
  if (typeof status !== "string") return undefined;
  if (status === "Ready") return true;
  return /^(Global cooldown|Casting)/.test(status) ? undefined : false;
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
  const spec = state?.spells?.[ability];
  const context = contextFor(state?.playerClass ?? spell.class);
  // An instant one now (a buff, the Veil) keeps the data's time in its text.
  const timed = !spell.channel && spec && spec.castTime > 0;
  return (
    <SpellTooltip
      spell={spell}
      context={timed ? { ...context, castMs: spec.castTime * 1000 } : context}
      facts={liveFacts(spell, spec)}
      shortcut={shortcut}
      status={availability(state, ability)}
      footer={instruction}
    />
  );
}
