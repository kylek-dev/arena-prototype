import { useState } from "react";
import {
  armorIcon,
  armorSlotLabels,
  armorSlots,
  emptySlotIcon,
  wornArmor,
  type ArmorPiece,
  type ArmorSlot,
} from "../../domain/armor";
import type { Appearance, Kit } from "../../domain/appearance";
import { Button } from "../../ui/Button";
import "./armor-slots.css";

function Eye({ open }: { open: boolean }) {
  return (
    <svg className="armor-eye" viewBox="0 0 20 20" aria-hidden="true">
      <path d="M1.5 10C4 6 7 4.3 10 4.3S16 6 18.5 10C16 14 13 15.7 10 15.7S4 14 1.5 10Z" />
      {open ? <circle cx="10" cy="10" r="2.7" /> : <path d="M3.5 17 16.5 3" />}
    </svg>
  );
}

/** The sockets left and right of the chosen piece, from head to foot. */
const sides: readonly (readonly ArmorSlot[])[] = [armorSlots.slice(0, 5), armorSlots.slice(5)];

function Picture({ slot, piece }: { slot: ArmorSlot; piece: ArmorPiece | undefined }) {
  return <img src={piece ? armorIcon(piece.icon) : emptySlotIcon(slot)} alt="" draggable={false} />;
}

/** What the character wears, as sockets round the chosen piece (ADR 0207).
 * A socket chooses its slot; its eye, or the button under the large
 * picture, hides the piece and shows it again. The chosen slot's list of
 * pieces to change to has its place below, once armor can be owned. */
export function ArmorSlots({
  kit,
  look,
  set,
}: {
  kit: Kit;
  look: Appearance;
  set: (next: Appearance) => void;
}) {
  const [open, setOpen] = useState<ArmorSlot>("head");
  const worn = wornArmor(new URLSearchParams(location.search).get("gear"), kit.id);
  const hidden = look.hiddenArmor ?? [];
  const toggle = (slot: ArmorSlot) =>
    set({
      ...look,
      hiddenArmor: armorSlots.filter((s) => (s === slot) !== hidden.includes(s)),
    });
  const state = (slot: ArmorSlot) => ({
    "data-hidden": hidden.includes(slot) || undefined,
    "data-empty": !worn[slot] || undefined,
  });
  return (
    <section className="armor" aria-label="Armor">
      <div className="armor-doll">
        {sides.map((slots) => (
          <div key={slots[0]} className="armor-side">
            {slots.map((slot) => {
              const label = armorSlotLabels[slot];
              const off = hidden.includes(slot);
              return (
                <div key={slot} className="armor-socket" {...state(slot)}>
                  <button
                    type="button"
                    className="armor-pick kit-slot"
                    aria-label={`${label}: ${worn[slot]?.name ?? "empty"}`}
                    aria-current={open === slot}
                    onClick={() => setOpen(slot)}
                  >
                    <Picture slot={slot} piece={worn[slot]} />
                  </button>
                  <button
                    type="button"
                    className="armor-toggle"
                    aria-label={`${off ? "Show" : "Hide"} ${label.toLowerCase()}`}
                    title={off ? "Show" : "Hide"}
                    onClick={() => toggle(slot)}
                  >
                    <Eye open={!off} />
                  </button>
                </div>
              );
            })}
          </div>
        ))}
        <div className="armor-chosen" {...state(open)}>
          <div className="armor-large">
            <Picture slot={open} piece={worn[open]} />
          </div>
          <h3 className="armor-name">{worn[open]?.name ?? "Empty"}</h3>
          <p className="armor-where">
            {armorSlotLabels[open]}
            {hidden.includes(open) && ", hidden"}
          </p>
          <Button size="2" variant="surface" color="gray" onClick={() => toggle(open)}>
            {hidden.includes(open) ? "Show" : "Hide"}
          </Button>
        </div>
      </div>
      <div className="armor-foot">
        <Button
          size="1"
          variant="soft"
          color="gray"
          disabled={!hidden.length}
          onClick={() => set({ ...look, hiddenArmor: [] })}
        >
          Show all
        </Button>
        <Button
          size="1"
          variant="soft"
          color="gray"
          disabled={hidden.length === armorSlots.length}
          onClick={() => set({ ...look, hiddenArmor: [...armorSlots] })}
        >
          Hide all
        </Button>
        <p className="customizer-note">Weapons always show.</p>
      </div>
    </section>
  );
}
