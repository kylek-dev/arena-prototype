import type { Entity } from "../../domain/units/selection";
import "./combat-mark.css";

/** Whether a unit's frame shows the combat mark (ADR 0202): it is known to
 * be in combat, alive and there. An unseen enemy's state is never known. */
export function showsCombat(unit: Entity | null): boolean {
  return !!unit?.inCombat && unit.health > 0 && !unit.hidden && !unit.disconnected;
}

/** The mark of a unit in combat: struck sparks on a small lozenge of black
 * stone, set on the rim of the frame. Its own drawing. */
export function CombatMark() {
  return (
    <span className="combat-mark" role="img" aria-label="In combat">
      <svg viewBox="0 0 32 32" aria-hidden="true">
        <path className="mark-stone" d="M16 1.5 30.5 16 16 30.5 1.5 16Z" />
        <path className="mark-bevel" d="M16 4.6 27.4 16 16 27.4 4.6 16Z" />
        <path
          className="mark-sparks"
          d="M16.6 5.6 18.3 12.2 23.6 9.2 20.6 14.3 26.2 16.6 20 18.1 21.8 23.4 17.3 20.2 14.6 26 13.6 19.8 8.6 22.2 11.6 17.5 5.8 15 12 13.6 10.2 9.4 14.7 11.7Z"
        />
        <path
          className="mark-core"
          d="M16.4 11.6 17.9 14.6 20.8 16.3 17.6 17.7 15.8 20.6 14.4 17.4 11.4 15.5 14.6 14.4Z"
        />
      </svg>
    </span>
  );
}
