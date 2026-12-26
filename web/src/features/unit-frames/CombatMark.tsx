import type { Entity } from "../../domain/units/selection";
import "./combat-mark.css";

/** Whether a unit's frame shows the combat mark (ADR 0202): it is known to
 * be in combat, alive and there. An unseen enemy's state is never known. */
export function showsCombat(unit: Entity | null): boolean {
  return !!unit?.inCombat && unit.health > 0 && !unit.hidden && !unit.disconnected;
}

/** The mark of a unit in combat: the user's crossed swords in a ring of black
 * stone, set on the rim of the frame. */
export function CombatMark() {
  return <span className="combat-mark" role="img" aria-label="In combat" />;
}
