import type { Slot } from "../../domain/action-bars/model";
import { SPELLS, iconImage, spellSchool } from "../../domain/abilities/catalog";
import { label, shortLabel } from "../../domain/bindings/model";
import { useConfigSelector } from "../../state/config";
import { engine, heldSlots, interaction, spellDragPreview, spellInBook } from "../../state/session";
import { useStore } from "../../state/store";
import { activateSlot } from "../../runtime/commands";
import { Hint, TooltipCard } from "../../ui/Tooltip";
import { SpellDetails } from "../abilities/SpellDetails";
import { beginSpellPress } from "../../runtime/spell-drag";
import { type ComponentProps, useRef } from "react";
import { Cooldown } from "./Cooldown";
import { SpellIcon } from "../abilities/SpellIcon";
import { useSlotView } from "./slot-view";
/** A slotted spell's tooltip, following the engine while it is open. */
function LiveDetails(props: Omit<ComponentProps<typeof SpellDetails>, "state">) {
  const state = useStore(engine, (s) => s);
  return <SpellDetails {...props} state={state} />;
}

export function ActionSlot({ slot, number }: { slot: Slot; number: number }) {
  const mode = useStore(interaction, (s) => s);
  const locked = useConfigSelector((c) => c.assignmentsLocked),
    pair = useConfigSelector((c) => c.bindings[`slot:${slot.id}`]);
  const saved = useConfigSelector((c) =>
    slot.rite ? c.rites.find((rite) => rite.id === slot.rite) : undefined,
  );
  const view = useSlotView(slot.ability, saved);
  const { ability, weapon, weaponStatus, shown, cooling, recharging, lockout, toggled } = view;
  const rite = view.riteName === null ? null : { name: view.riteName, errors: view.riteErrors };
  const weaponIcon = weapon ? iconImage(view.weaponIcon) : undefined;
  const meta = ability ? SPELLS[ability] : null;
  const eligibility = useRef({ pointer: false, focus: false });
  const dropTarget = useStore(spellDragPreview, (preview) => preview?.target === slot.id);
  const keyHeld = useStore(heldSlots, (slots) => slots.has(slot.id));
  const inBook = useStore(spellInBook, (spell) => spell !== null && spell === shown);
  function hover(kind: "pointer" | "focus", active: boolean) {
    eligibility.current[kind] = active;
    const eligible = eligibility.current.pointer || eligibility.current.focus;
    const m = interaction.get();
    if (m.quick)
      interaction.set({
        ...m,
        hovered: eligible ? slot.id : m.hovered === slot.id ? null : m.hovered,
      });
  }
  return (
    <Hint
      text={
        rite && !ability ? (
          <TooltipCard
            title={rite.name}
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            description={
              rite.errors > 0
                ? `${rite.errors} ${rite.errors === 1 ? "problem" : "problems"}. Open Rites to fix.`
                : "No line applies now."
            }
          />
        ) : rite && ability ? (
          <LiveDetails
            ability={ability}
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            instruction={`Rite: ${rite.name}${
              rite.errors > 0
                ? ` (${rite.errors} ${rite.errors === 1 ? "problem" : "problems"})`
                : ""
            }`}
          />
        ) : weapon ? (
          <TooltipCard
            title="Attack"
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            description="Your weapon swings at your target while it is in reach. Off the global cooldown."
            footer={weaponStatus === "Ready" ? undefined : weaponStatus}
          />
        ) : ability ? (
          <LiveDetails
            ability={ability}
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            instruction={
              locked
                ? "Locked. Unlock in Settings → Action bars."
                : "Drag to move · Shift-drag to copy · Drop outside to remove"
            }
          />
        ) : (
          <TooltipCard
            title="Empty slot"
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            description="Drag a spell here."
            footer={locked ? "Locked. Unlock in Settings → Action bars." : undefined}
          />
        )
      }
    >
      <button
        className={`action-slot ${mode.quick && mode.hovered === slot.id ? "binding-hover" : ""} ${dropTarget ? "drop-target" : ""} ${ability || weapon || rite ? "" : "empty"} ${keyHeld ? "key-held" : ""}`}
        data-spell-drop-slot={slot.id}
        data-unusable={
          ability ? view.tint : weapon && weaponStatus !== "Ready" ? "unavailable" : undefined
        }
        data-weapon-attack={weapon ? "true" : undefined}
        data-rite={rite ? "true" : undefined}
        data-in-book={inBook ? "true" : undefined}
        data-buffered={view.buffered ? "true" : undefined}
        data-locked={lockout !== null ? "true" : undefined}
        data-modified={view.modified ? "true" : undefined}
        data-proc={view.proc ? "true" : undefined}
        data-waits={view.waits ? "true" : undefined}
        data-recharging={recharging ? "true" : undefined}
        data-toggled={toggled ? "true" : undefined}
        // A rite drags as itself (its spell only shows in the preview).
        data-spell-draggable={!locked && !!ability && !mode.quick && !mode.layout}
        aria-label={`Slot ${number} ${
          rite
            ? `rite ${rite.name}${meta ? `: ${meta.name}` : ""}${rite.errors > 0 ? " (has problems)" : ""}`
            : weapon
              ? "Attack"
              : meta
                ? meta.name
                : "empty"
        }${toggled ? " (active: press to leave)" : ""}`}
        aria-disabled={weapon ? weaponStatus !== "Ready" : !ability || !view.ready}
        draggable={false}
        onMouseEnter={() => hover("pointer", true)}
        onMouseLeave={() => hover("pointer", false)}
        onFocus={() => hover("focus", true)}
        onBlur={() => hover("focus", false)}
        onPointerDown={(event) => {
          if (!locked && ability)
            beginSpellPress(event, { ability, source: slot.id }, rite ? slot.rite : undefined);
        }}
        onClick={() => {
          if (!mode.quick && !mode.layout && mode.panel !== "spellbook") activateSlot(slot.id);
        }}
        onDragStart={(event) => event.preventDefault()}
      >
        <kbd>{shortLabel(pair?.find(Boolean) ?? null)}</kbd>
        {weapon && weaponIcon ? (
          <img
            className="spell-icon"
            src={weaponIcon.x1}
            srcSet={`${weaponIcon.x1} 1x, ${weaponIcon.x2} 2x`}
            alt=""
            draggable={false}
          />
        ) : weapon ? (
          <span className="spell-symbol weapon-attack" aria-hidden="true">
            {"\u2694\uFE0E"}
          </span>
        ) : meta ? (
          <SpellIcon
            spell={toggled && meta.toggle?.icon ? { ...meta, icon: meta.toggle.icon } : meta}
          />
        ) : (
          <span className="spell-symbol" aria-hidden="true">
            ·
          </span>
        )}
        {rite && (
          <span
            className={rite.errors > 0 ? "rite-mark rite-mark-warning" : "rite-mark"}
            aria-hidden="true"
          >
            {rite.errors > 0 ? "!" : "\u2261\uFE0E"}
          </span>
        )}
        {toggled && (
          <span className="toggle-leave" aria-hidden="true">
            {"\u21E5\uFE0E"}
          </span>
        )}
        {ability && (cooling || recharging) && lockout === null && <Cooldown ability={ability} />}
        {view.maxCharges !== undefined && (
          <span
            className="spell-charges"
            aria-label={`${view.charges} of ${view.maxCharges} charges`}
          >
            {view.charges}
          </span>
        )}
        {ability && lockout !== null && (
          <span className="school-lockout" aria-hidden="true">
            <span className="school-lockout-school">{spellSchool(ability)}</span>
            <span className="school-lockout-time">{lockout}</span>
          </span>
        )}
      </button>
    </Hint>
  );
}
