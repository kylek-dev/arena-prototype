import { Text } from "@radix-ui/themes";
import { useEffect } from "react";
import {
  byRarity,
  kindName,
  levelShare,
  levelText,
  oddsLines,
  rarityName,
} from "../../domain/rewards";
import "./rewards.css";
import { Forge } from "./Forge";
import { GlowPicker } from "./GlowPicker";
import { inventory, loadInventory } from "../../state/inventory";
import { useStore } from "../../state/store";

const number = new Intl.NumberFormat("en-US");

/** The logged-in player's level, currencies and cosmetics by rarity, and
 * the published drop odds (ADR 0090). Nothing here changes a match. */
export function Inventory() {
  const state = useStore(inventory, (i) => i);
  useEffect(() => {
    void loadInventory();
  }, []);
  if (state.status === "unavailable")
    return (
      <Text size="2" color="gray" role="status">
        Your inventory cannot be loaded at the moment.
      </Text>
    );
  const read = state.inventory;
  if (!read)
    return (
      <Text size="2" color="gray" role="status">
        Loading your inventory.
      </Text>
    );
  const groups = byRarity(read.items);
  const { wallet } = read;
  return (
    <div className="inventory">
      <div className="inventory-level">
        <div
          className="rewards-bar"
          role="meter"
          aria-label="Experience"
          aria-valuemin={0}
          aria-valuemax={read.level.needed}
          aria-valuenow={read.level.into}
          aria-valuetext={levelText(read.level)}
        >
          <span style={{ width: `${Math.round(levelShare(read.level) * 100)}%` }} />
        </div>
        <Text size="2">{levelText(read.level)}</Text>
      </div>
      <dl className="inventory-wallet" aria-label="Currencies">
        <div>
          <dt>Marks</dt>
          <dd>{number.format(wallet.marks)}</dd>
        </div>
        <div>
          <dt>Glory</dt>
          <dd>
            {number.format(wallet.glory)}
            <Text size="1" color="gray">
              {" "}
              ({number.format(wallet.gloryThisWeek)} / {number.format(wallet.gloryCap)} this week)
            </Text>
          </dd>
        </div>
        <div>
          <dt>Materials</dt>
          <dd>{number.format(wallet.materials)}</dd>
        </div>
      </dl>
      <Text size="2" as="p" className="inventory-count">
        {read.items.length} of {read.catalogueSize} items collected.
      </Text>
      {groups.length === 0 ? (
        <Text size="2" color="gray" as="p" role="status">
          No items yet. Finished queue matches can drop dyes, banners, titles, spell looks and
          weapon glows.
        </Text>
      ) : (
        groups.map(([rarity, items]) => (
          <section key={rarity} className={`inventory-group rarity-${rarity}`}>
            <h3>
              {rarityName(rarity)} ({items.length})
            </h3>
            <ul>
              {items.map((item) => (
                <li key={item.id}>
                  <span className="inventory-item-name">{item.name}</span>
                  <span className="inventory-item-kind">{kindName(item.kind)}</span>
                </li>
              ))}
            </ul>
          </section>
        ))
      )}
      <GlowPicker read={read} />
      <Forge read={read} />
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
    </div>
  );
}
