import { Text } from "@radix-ui/themes";
import { byRarity, kindName, oddsLines, rarityName, type Inventory } from "../../domain/rewards";
import { ItemIcon } from "./ItemIcon";

/** The Collection tab (ADR 0090): every owned cosmetic by rarity, rarest
 * first, and the published drop rates. */
export function Collection({ read }: { read: Inventory }) {
  const groups = byRarity(read.items);
  return (
    <section className="collection" aria-label="Collection">
      <Text size="2" as="p" className="inventory-count">
        {read.items.length} of {read.catalogueSize} items collected.
      </Text>
      {groups.length === 0 ? (
        <Text size="2" color="gray" as="p" role="status">
          No items yet. Finished queue matches can drop dyes, banners, titles, spell looks and
          infusions.
        </Text>
      ) : (
        groups.map(([rarity, items]) => (
          <section key={rarity} className={`inventory-group rarity-${rarity}`}>
            <h3>
              {rarityName(rarity)} ({items.length})
            </h3>
            <ul className="item-rows">
              {items.map((item) => (
                <li key={item.id} className="item-row kit-well">
                  <ItemIcon item={item} />
                  <span className="item-name">{item.name}</span>
                  <span className="item-kind">{kindName(item.kind)}</span>
                </li>
              ))}
            </ul>
          </section>
        ))
      )}
      <details className="inventory-odds">
        <summary>Drop rates</summary>
        <ul>
          {oddsLines(read.odds).map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
        <Text size="1" color="gray" as="p">
          Items are looks only: none changes a match. A duplicate is salvaged into Materials.
        </Text>
      </details>
    </section>
  );
}
