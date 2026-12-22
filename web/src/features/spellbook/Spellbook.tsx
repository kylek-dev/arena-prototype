import { useMemo } from "react";
import { useConfigSelector, updateConfig } from "../../state/config";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { beginSpellPress } from "../../runtime/spell-drag";
import { ABILITY_IDS } from "../../domain/action-bars/model";
import { unplacedSpells } from "../../domain/action-bars/unplaced";
import { ownKit } from "../../domain/classes";
import { DEFAULT_CLASS } from "../../generated/spells.js";
import { ClassGuideButton } from "../class-guide/ClassGuide";
import { SPELLS } from "../../domain/abilities/catalog";
import { Hint } from "../../ui/Tooltip";
import { SpellDetails } from "../abilities/SpellDetails";
import { SpellIcon } from "../abilities/SpellIcon";
import { Button } from "@radix-ui/themes";
import "./spellbook.css";

/** The hint on a spell that no action bar slot holds, directly or in a rite. */
export const UNPLACED_HINT = "Not on your action bars.";

export function Spellbook() {
  const state = useStore(engine, (s) => s);
  const locked = useConfigSelector((c) => c.assignmentsLocked);
  // The player's own kit (ADR 0097): another class's spells are not listed.
  const kit = ownKit(state);
  const bars = useConfigSelector((c) => c.bars);
  const rites = useConfigSelector((c) => c.rites);
  // The castable spells no slot of the bars in play holds, highlighted so
  // the player sees what is left to place.
  const unplaced = useMemo(() => unplacedSpells(bars, rites, kit), [bars, rites, kit]);

  return (
    <div className="stack">
      {locked && (
        <Button
          variant="soft"
          onClick={() => updateConfig((c) => ({ ...c, assignmentsLocked: false }))}
        >
          Unlock spell dragging
        </Button>
      )}
      <div className="spellbook-grid" role="group" aria-label="Known spells">
        {ABILITY_IDS.filter((ability) => kit.has(ability)).map((ability) => {
          const spell = SPELLS[ability];
          const missing = unplaced.has(ability);
          const how = locked
            ? "Assignments are locked. Unlock in Settings → Action bars."
            : `Drag onto an action slot. This copies ${spell.name} and never casts it.`;
          return (
            <Hint
              key={ability}
              text={
                <SpellDetails
                  ability={ability}
                  state={state}
                  instruction={missing ? `${UNPLACED_HINT} ${how}` : how}
                />
              }
            >
              <button
                className="action-slot spellbook-icon"
                aria-label={`${spell.name} spell`}
                aria-description={missing ? UNPLACED_HINT : undefined}
                data-unplaced={missing || undefined}
                data-spell-draggable={!locked}
                draggable={false}
                onPointerDown={(event) => beginSpellPress(event, { ability })}
                onDragStart={(event) => event.preventDefault()}
              >
                <SpellIcon spell={spell} />
              </button>
            </Hint>
          );
        })}
      </div>
      {/* The player's own class guide (ADR 0124), after the spells. */}
      <div className="spellbook-guide">
        <ClassGuideButton id={state?.playerClass ?? DEFAULT_CLASS} label="Class guide" />
      </div>
    </div>
  );
}
