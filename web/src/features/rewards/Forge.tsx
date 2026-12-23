import { Button, Text } from "@radix-ui/themes";
import { forgeRow, itemMatches, rarityName, type Inventory } from "../../domain/rewards";
import { craft, forgeState } from "../../state/inventory";
import { useStore } from "../../state/store";
import { ItemIcon } from "./ItemIcon";

const number = new Intl.NumberFormat("en-US");

/** The Forge tab (ADR 0150): the infusions it makes for Materials, by
 * rarity and price, what is owned already, and what was just made. */
export function Forge({ read, query }: { read: Inventory; query: string }) {
  const state = useStore(forgeState, (s) => s);
  if (!read.forge.length)
    return (
      <Text size="2" color="gray" as="p" role="status">
        The forge has nothing to make yet.
      </Text>
    );
  const made = read.forge.filter((item) => itemMatches(query, item));
  const owned = new Set(read.items.map((item) => item.id));
  const materials = read.wallet.materials;
  return (
    <section className="forge" aria-label="Forge">
      <Text size="1" color="gray" as="p">
        Make an infusion for Materials, which duplicate drops are salvaged into.
      </Text>
      <p className="forge-result" role="status" aria-live="polite">
        {state.made
          ? `Forged ${state.made.name}. ${number.format(materials)} Materials left.`
          : (state.error ?? "")}
      </p>
      {made.length === 0 && (
        <p className="search-nothing" role="status">
          No infusion matches “{query.trim()}”.
        </p>
      )}
      <ul>
        {made.map((item) => {
          const row = forgeRow(item, owned, materials);
          const busy = state.busy === item.id;
          return (
            <li key={item.id} className={`forge-row kit-well rarity-${item.rarity} ${row.state}`}>
              <ItemIcon item={item} />
              <span className="forge-label">
                <span className="forge-name">{item.name}</span>
                <span className="forge-kind">{rarityName(item.rarity)}</span>
              </span>
              <span className="forge-price">{row.text}</span>
              {row.state === "owned" ? (
                <span className="forge-owned">Owned</span>
              ) : (
                <Button
                  type="button"
                  size="1"
                  variant="soft"
                  color="gray"
                  className="kit-button"
                  disabled={row.state !== "ready" || state.busy !== null}
                  title={row.short ? `${number.format(row.short)} Materials short` : undefined}
                  onClick={() => void craft(item.id)}
                >
                  {busy ? "Forging" : "Forge"}
                </Button>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
