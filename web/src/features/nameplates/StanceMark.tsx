import { useEffect, useState, type CSSProperties } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import type { Aura } from "../../domain/units/auras";
import { SpellIcon } from "../abilities/SpellIcon";

/** How long the icon stands (ms): its animation in nameplates.css. */
const MARK_MS = 1500;

/** The icon of the stance a unit has just taken, over its head for a moment
 * (the user, 2027-01-01): a stance changes nothing on the body. Nothing shows
 * for the stance a unit is first seen in. */
export function StanceMark({
  stance,
  translate,
  depth,
  above,
}: {
  stance: Aura["spell"] | null;
  translate: string;
  depth: number | undefined;
  /** What already stands over the anchor (px, unscaled). */
  above: number;
}) {
  const [seen, setSeen] = useState(stance);
  const [mark, setMark] = useState<{ stance: Aura["spell"]; turn: number } | null>(null);
  if (stance !== seen) {
    setSeen(stance);
    setMark(seen && stance ? { stance, turn: (mark?.turn ?? 0) + 1 } : null);
  }
  const turn = mark?.turn;
  useEffect(() => {
    if (turn === undefined) return;
    const timer = setTimeout(() => setMark(null), MARK_MS);
    return () => clearTimeout(timer);
  }, [turn]);
  const spell = mark && SPELLS[mark.stance];
  if (!mark || !spell) return null;
  return (
    <span
      className="stance-mark"
      aria-hidden="true"
      style={
        {
          translate,
          zIndex: depth,
          "--mark-above": `${above}px`,
        } as CSSProperties
      }
    >
      <span key={mark.turn} className="stance-mark-icon">
        <SpellIcon spell={spell} />
      </span>
    </span>
  );
}
