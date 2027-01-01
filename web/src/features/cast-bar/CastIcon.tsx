import { SPELLS } from "../../domain/abilities/catalog";
import type { SpellKey } from "../../domain/casting";
import { SpellIcon } from "../abilities/SpellIcon";
import guardArt from "../../../../assets/ui/cast-guard.webp?url";

/** The picture of the spell being cast, left of every cast bar; set in a
 * shield while no interrupt can stop the cast. */
export function CastIcon({ spell, guarded = false }: { spell: SpellKey; guarded?: boolean }) {
  return (
    <span className={`cast-icon${guarded ? " guarded" : ""}`} aria-hidden="true">
      <span className="cast-icon-face">
        <SpellIcon spell={SPELLS[spell]} />
      </span>
      {guarded && <img className="cast-guard" src={guardArt} alt="" draggable={false} />}
    </span>
  );
}
