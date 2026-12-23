import type { Slot } from "../../domain/action-bars/model";
import {
  SPELLS,
  actionTint,
  iconImage,
  availability,
  spellCooldown,
  spellRecharge,
  spellLockout,
  spellSchool,
  toggledOn,
} from "../../domain/abilities/catalog";
import { label, shortLabel } from "../../domain/bindings/model";
import { useConfigSelector } from "../../state/config";
import { engine, heldSlots, interaction, spellDragPreview, spellInBook } from "../../state/session";
import { useStore } from "../../state/store";
import { activateSlot } from "../../runtime/commands";
import { Hint, TooltipCard } from "../../ui/Tooltip";
import { SpellDetails } from "../abilities/SpellDetails";
import { beginSpellPress } from "../../runtime/spell-drag";
import { useRef } from "react";
import { Cooldown } from "./Cooldown";
import { SpellIcon } from "../abilities/SpellIcon";
import { isWeaponAttackSlot, ownKit, weaponAttackIcon } from "../../domain/classes";
import { riteDisplay } from "../../runtime/rites";
export function ActionSlot({ slot, number }: { slot: Slot; number: number }) {
  const state = useStore(engine, (s) => s),
    mode = useStore(interaction, (s) => s);
  const locked = useConfigSelector((c) => c.assignmentsLocked),
    pair = useConfigSelector((c) => c.bindings[`slot:${slot.id}`]);
  // A spell outside the player's own kit (ADR 0097) shows as an empty
  // slot; the profile keeps it for a class that has it.
  // The attack slot of a class with a weapon (ADR 0125) holds its weapon
  // attack, not the basic spell the profile keeps there.
  // A rite (the game's macros) shows the spell its next press would cast,
  // with that spell's icon, cooldown and charges, as a slot holding it
  // would; its own mark tells it apart.
  const saved = useConfigSelector((c) =>
    slot.rite ? c.rites.find((rite) => rite.id === slot.rite) : undefined,
  );
  const rite = saved ? riteDisplay(saved.id, state) : null;
  const weapon = !rite && isWeaponAttackSlot(state, slot.ability);
  const shown = rite ? rite.spell : slot.ability;
  const ability = !weapon && shown && ownKit(state).has(shown) ? shown : null;
  const weaponStatus = weapon ? (state?.attackStatus ?? "") : "";
  // Its painted icon once step d prepares it; the crossed swords until then.
  const weaponIcon = weapon ? iconImage(weaponAttackIcon(state)) : undefined;
  const meta = ability ? SPELLS[ability] : null;
  const status = ability ? availability(state, ability) : "";
  const cooling = !!ability && spellCooldown(state, ability) > 0;
  // A charge coming back while another is held: a lighter sweep over a
  // usable slot (the user's request of 2026-12-21).
  const recharging = !!ability && !cooling && spellRecharge(state, ability) !== null;
  // Its school locked by an interrupt (ADR 0107): greyed with the timer.
  const lockout = ability ? spellLockout(state, ability) : 0;
  // Charges held and a modifier at work (ADR 0114).
  const live = ability ? state?.spells?.[ability] : undefined;
  // A toggle in its own stealth (ADR 0146: the Veil): a press leaves it,
  // so the slot shows the "leave" look, from the snapshot's auras.
  const toggled = !!ability && toggledOn(state, ability);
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
                ? `This rite has ${rite.errors} ${rite.errors === 1 ? "problem" : "problems"}. Fix ${rite.errors === 1 ? "it" : "them"} in Rites.`
                : "Rite: no line of it casts a spell of yours now."
            }
            footer="Edit it in Rites."
          />
        ) : rite && ability ? (
          <SpellDetails
            ability={ability}
            state={state}
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            instruction={`Rite: ${rite.name}${
              rite.errors > 0
                ? ` (${rite.errors} ${rite.errors === 1 ? "problem" : "problems"})`
                : ""
            }. Its next press casts this. Edit it in Rites.`}
          />
        ) : weapon ? (
          <TooltipCard
            title="Attack"
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            description="Turns your auto attack on: your weapon swings at your target whenever it is in reach, goes with your target when you change it and stops when you have none. No cast and no global cooldown."
            footer={weaponStatus === "Ready" ? undefined : weaponStatus}
          />
        ) : ability ? (
          <SpellDetails
            ability={ability}
            state={state}
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            instruction={
              locked
                ? "Assignments locked. Unlock in Settings → Action bars."
                : "Drag to move or swap · Shift-drag to copy. Drop on the arena to remove."
            }
          />
        ) : (
          <TooltipCard
            title="Empty slot"
            shortcut={pair?.filter(Boolean).map(label).join(" / ") || "Unbound"}
            description="Place a spell from Spells."
            footer={locked ? "Assignments locked. Unlock in Settings → Action bars." : undefined}
          />
        )
      }
    >
      <button
        className={`action-slot ${mode.quick && mode.hovered === slot.id ? "binding-hover" : ""} ${dropTarget ? "drop-target" : ""} ${ability || weapon || rite ? "" : "empty"} ${keyHeld ? "key-held" : ""}`}
        data-spell-drop-slot={slot.id}
        data-unusable={
          ability
            ? actionTint(state, ability)
            : weapon && weaponStatus !== "Ready"
              ? "unavailable"
              : undefined
        }
        data-weapon-attack={weapon ? "true" : undefined}
        data-rite={rite ? "true" : undefined}
        data-in-book={inBook ? "true" : undefined}
        data-buffered={!!ability && state?.player.buffered === ability ? "true" : undefined}
        data-locked={lockout > 0 ? "true" : undefined}
        data-modified={live?.modified ? "true" : undefined}
        data-proc={live?.proc ? "true" : undefined}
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
        aria-disabled={weapon ? weaponStatus !== "Ready" : !ability || status !== "Ready"}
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
        {ability && (cooling || recharging) && lockout === 0 && <Cooldown ability={ability} />}
        {live?.maxCharges !== undefined && (
          <span
            className="spell-charges"
            aria-label={`${live.charges} of ${live.maxCharges} charges`}
          >
            {live.charges}
          </span>
        )}
        {ability && lockout > 0 && (
          <span className="school-lockout" aria-hidden="true">
            <span className="school-lockout-school">{spellSchool(ability)}</span>
            <span className="school-lockout-time">{lockout.toFixed(1)}</span>
          </span>
        )}
      </button>
    </Hint>
  );
}
