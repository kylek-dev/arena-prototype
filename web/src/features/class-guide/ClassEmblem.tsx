import type { ClassRow } from "../../generated/spells.js";
import { classEmblem } from "../../domain/class-icons";

/** The class's painted emblem (ADR 0120, amended), a square tile beside
 * its name in the class dropdown and the class guide; nothing until the
 * emblem is prepared, so the name stands alone. Decorative: the name
 * carries the meaning. */
export function ClassEmblem({
  row,
  className,
}: {
  row: Pick<ClassRow, "emblem">;
  className: string;
}) {
  const emblem = classEmblem(row);
  if (!emblem) return null;
  return (
    <span className={className} aria-hidden="true">
      <img
        className="class-emblem"
        src={emblem.x1}
        srcSet={`${emblem.x1} 1x, ${emblem.x2} 2x`}
        alt=""
        draggable={false}
      />
    </span>
  );
}
