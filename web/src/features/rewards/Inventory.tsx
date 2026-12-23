import { Tabs, Text } from "@radix-ui/themes";
import { useEffect, useState } from "react";
import { shownName } from "../../domain/account";
import { levelShare, levelText, type Inventory as InventoryRead } from "../../domain/rewards";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { inventory, loadInventory } from "../../state/inventory";
import { createStore, useStore } from "../../state/store";
import { inventoryTab, type InventoryTab } from "../../state/windows";
import { SearchField } from "../../ui/SearchField";
import { Hint } from "../../ui/Tooltip";
import "./rewards.css";
import { Bags } from "./Bags";
import { Collection } from "./Collection";
import { Forge } from "./Forge";
import { Infusions } from "./Infusions";
import { Titles } from "./Titles";

const number = new Intl.NumberFormat("en-US");
const NO_ACCOUNT = createStore(LOADING_ACCOUNT);

/** The Inventory window's tabs (ADR 0153), in order. */
export const INVENTORY_TABS: { id: InventoryTab; label: string; hint: string }[] = [
  { id: "bags", label: "Bags", hint: "Your dyes and banners. Drag them to arrange your bags." },
  { id: "infusions", label: "Infusions", hint: "Choose the infusion each weapon wears." },
  { id: "forge", label: "Forge", hint: "Make infusions with Materials." },
  { id: "titles", label: "Titles", hint: "Choose the title shown with your name." },
  { id: "collection", label: "Collection", hint: "Every item you own, and the drop rates." },
];

/** Level and currencies, under every tab. */
export function InventorySummary({ read }: { read: InventoryRead }) {
  const { wallet } = read;
  return (
    <div className="inventory-summary kit-divided">
      <div className="inventory-level">
        <div
          className="rewards-bar kit-bar"
          role="meter"
          aria-label="Experience"
          aria-valuemin={0}
          aria-valuemax={read.level.needed}
          aria-valuenow={read.level.into}
          aria-valuetext={levelText(read.level)}
        >
          <span style={{ width: `${Math.round(levelShare(read.level) * 100)}%` }} />
        </div>
        <span className="inventory-level-text">{levelText(read.level)}</span>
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
            <span className="inventory-wallet-note">
              {" "}
              ({number.format(wallet.gloryThisWeek)} / {number.format(wallet.gloryCap)} this week)
            </span>
          </dd>
        </div>
        <div>
          <dt>Materials</dt>
          <dd>{number.format(wallet.materials)}</dd>
        </div>
      </dl>
    </div>
  );
}

/** The logged-in player's items in tabs (ADRs 0090, 0150, 0153): Bags,
 * Infusions, Forge, Titles and Collection, with the level and currencies
 * under every tab. Nothing here changes a match. */
export function Inventory() {
  const state = useStore(inventory, (i) => i);
  // A search belongs to its tab: another one opens with everything shown.
  const [asked, setAsked] = useState({ tab: "", query: "" });
  const tab = useStore(inventoryTab, (t) => t);
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  useEffect(() => {
    void loadInventory();
  }, []);
  if (state.status === "unavailable")
    return (
      <Text size="2" color="gray" role="status" className="inventory-message">
        Your inventory cannot be loaded at the moment.
      </Text>
    );
  const read = state.inventory;
  if (!read)
    return (
      <Text size="2" color="gray" role="status" className="inventory-message">
        Loading your inventory.
      </Text>
    );
  const query = asked.tab === tab ? asked.query : "";
  const label = INVENTORY_TABS.find((entry) => entry.id === tab)!.label.toLowerCase();
  return (
    <div className="inventory">
      <Tabs.Root
        className="play-tabs inventory-tabs"
        value={tab}
        onValueChange={(value) => inventoryTab.set(value as InventoryTab)}
      >
        <Tabs.List className="play-tabs-list kit-tabs" aria-label="Inventory" size="1">
          {INVENTORY_TABS.map((entry) => (
            // The tooltip sits inside the trigger, as in the Play window.
            <Tabs.Trigger key={entry.id} value={entry.id} className="kit-tab">
              <Hint text={entry.hint} className="kit-tooltip">
                <span className="kit-tab-label" data-tab-icon={entry.id}>
                  {entry.label}
                </span>
              </Hint>
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        <SearchField
          className="inventory-search"
          label={`Search ${label}`}
          value={query}
          onChange={(value) => setAsked({ tab, query: value })}
        />
        <Tabs.Content value={tab} className="play-tab-panel inventory-tab-panel kit-above-divider">
          {tab === "bags" ? (
            <Bags read={read} account={me?.account ?? ""} query={query} />
          ) : tab === "infusions" ? (
            <Infusions read={read} query={query} />
          ) : tab === "forge" ? (
            <Forge read={read} query={query} />
          ) : tab === "titles" ? (
            <Titles read={read} name={shownName(me) ?? "Your name"} query={query} />
          ) : (
            <Collection read={read} query={query} />
          )}
        </Tabs.Content>
      </Tabs.Root>
      <InventorySummary read={read} />
    </div>
  );
}
