import { useRef } from "react";
import type { Snapshot } from "../../bridge/snapshot";
import {
  actionTint,
  availability,
  onlyWaits,
  spellCooldown,
  spellLockout,
  spellRecharge,
  toggledOn,
} from "../../domain/abilities/catalog";
import type { AbilityId } from "../../domain/action-bars/model";
import { isWeaponAttackSlot, ownKit, weaponAttackIcon } from "../../domain/classes";
import { riteDisplay } from "../../runtime/rites";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";

/** Everything an action slot shows of the engine's state, as plain values:
 * two views alike draw the same slot. A slot reads the state here and
 * nowhere else, so it is drawn again only when this changes (ADR 0204). */
export function slotView(
  state: Snapshot | null,
  slotAbility: AbilityId | null | undefined,
  riteId: string | null,
) {
  // A rite (the game's macros) shows the spell its next press would cast,
  // with that spell's icon, cooldown and charges, as a slot holding it
  // would; its own mark tells it apart.
  const rite = riteId === null ? null : riteDisplay(riteId, state);
  // The attack slot of a class with a weapon (ADR 0125) holds its weapon
  // attack, not the basic spell the profile keeps there.
  const weapon = !rite && isWeaponAttackSlot(state, slotAbility);
  const shown = (rite ? rite.spell : slotAbility) ?? null;
  // A spell outside the player's own kit (ADR 0097) shows as an empty
  // slot; the profile keeps it for a class that has it.
  const ability = !weapon && shown && ownKit(state).has(shown) ? shown : null;
  const status = ability ? availability(state, ability) : "";
  const cooling = !!ability && spellCooldown(state, ability) > 0;
  const lockout = ability ? spellLockout(state, ability) : 0;
  const live = ability ? state?.spells?.[ability] : undefined;
  return {
    riteName: rite?.name ?? null,
    riteErrors: rite?.errors ?? 0,
    weapon,
    weaponStatus: weapon ? (state?.attackStatus ?? "") : "",
    // Its painted icon once step d prepares it; the crossed swords until then.
    weaponIcon: weapon ? weaponAttackIcon(state) : null,
    shown,
    ability,
    ready: status === "Ready",
    tint: ability ? actionTint(state, ability) : undefined,
    cooling,
    // A charge coming back while another is held: a lighter sweep over a
    // usable slot (the user's request of 2026-12-21).
    recharging: !!ability && !cooling && spellRecharge(state, ability) !== null,
    // Its school locked by an interrupt (ADR 0107): greyed with the timer.
    lockout: lockout > 0 ? lockout.toFixed(1) : null,
    // Charges held and a modifier at work (ADR 0114).
    charges: live?.charges,
    maxCharges: live?.maxCharges,
    modified: !!live?.modified,
    proc: !!live?.proc,
    // Kept alight while only the GCD or the current cast is in the way.
    waits: !!ability && !!live?.proc && onlyWaits(state, ability),
    // A toggle in its own stealth (ADR 0146: the Veil): a press leaves it,
    // so the slot shows the "leave" look, from the snapshot's auras.
    toggled: !!ability && toggledOn(state, ability),
    buffered: !!ability && state?.player.buffered === ability,
  };
}
export type SlotView = ReturnType<typeof slotView>;

export function sameView(a: SlotView, b: SlotView): boolean {
  for (const key in a) {
    if (!Object.is(a[key as keyof SlotView], b[key as keyof SlotView])) return false;
  }
  return true;
}

/** `slotView` of the engine's state now, the same object while nothing the
 * slot shows changed. `saved` is the rite as saved: an edited one is read
 * again at once. */
export function useSlotView(
  slotAbility: AbilityId | null | undefined,
  saved: { id: string } | undefined,
): SlotView {
  const last = useRef<{
    state: Snapshot | null;
    ability: typeof slotAbility;
    saved: typeof saved;
    view: SlotView;
  } | null>(null);
  return useStore(engine, (state) => {
    const held = last.current;
    if (held && held.state === state && held.ability === slotAbility && held.saved === saved)
      return held.view;
    const next = slotView(state, slotAbility, saved?.id ?? null);
    const view = held && sameView(held.view, next) ? held.view : next;
    last.current = { state, ability: slotAbility, saved, view };
    return view;
  });
}
