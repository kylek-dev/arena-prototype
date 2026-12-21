import { titlePosition, type Item } from "../../domain/rewards";

/** A name with its title before or after it ("Arena Veteran Rook", "Rook
 * the Bold"), the title in its rarity's colour. */
export function TitledName({
  name,
  title,
}: {
  name: string;
  title: Pick<Item, "name" | "position" | "rarity"> | null;
}) {
  if (!title) return <>{name}</>;
  const part = <span className={`title-part rarity-${title.rarity}`}>{title.name}</span>;
  return titlePosition(title) === "prefix" ? (
    <>
      {part} {name}
    </>
  ) : (
    <>
      {name} {part}
    </>
  );
}
