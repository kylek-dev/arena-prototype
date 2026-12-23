import { Text } from "@radix-ui/themes";
import { listed } from "../../domain/collection";
import { kindName, oddsLines, rarityName, type Inventory } from "../../domain/rewards";
import { ItemIcon } from "./ItemIcon";

/** The Collection tab (ADR 0090): every cosmetic in one list, the owned
 * ones first, and the published drop rates. */
export function Collection({ read }: { read: Inventory }) {
  const items = listed(read.items);
  return (
    <section className="collection" aria-label="Collection">
      <Text size="2" as="p" className="inventory-count">
        {read.items.length} of {read.catalogueSize} items collected.
      </Text>
      <ul className="item-rows" aria-label="All items">
        {items.map((item) => (
          <li
            key={item.id}
            className={`item-row kit-well rarity-${item.rarity}`}
            data-owned={item.owned}
          >
            <ItemIcon item={item} />
            <span className="choice-words">
              <span className="item-name">{item.name}</span>
              <span className="choice-detail">
                {rarityName(item.rarity)} {kindName(item.kind).toLowerCase()}
              </span>
            </span>
            <span className="item-kind">{item.owned ? "Owned" : "Not owned"}</span>
          </li>
        ))}
      </ul>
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
