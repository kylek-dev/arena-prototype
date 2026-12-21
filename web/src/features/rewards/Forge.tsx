import { Button, Text } from "@radix-ui/themes";
import { forgeRow, rarityName, type Inventory } from "../../domain/rewards";
import { craft, forgeState } from "../../state/inventory";
import { useStore } from "../../state/store";

const number = new Intl.NumberFormat("en-US");

/** The forge (ADR 0150): what it makes for Materials, by rarity and
 * price, what is owned already, and what was just made. */
export function Forge({ read }: { read: Inventory }) {
  const state = useStore(forgeState, (s) => s);
  if (!read.forge.length) return null;
  const owned = new Set(read.items.map((item) => item.id));
  const materials = read.wallet.materials;
  return (
    <section className="forge" aria-label="Forge">
      <h3>Forge</h3>
      <Text size="1" color="gray" as="p">
        Make a weapon glow for Materials, which duplicate drops are salvaged into.
      </Text>
      <p className="forge-result" role="status" aria-live="polite">
        {state.made
          ? `Forged ${state.made.name}. ${number.format(materials)} Materials left.`
          : (state.error ?? "")}
      </p>
      <ul>
        {read.forge.map((item) => {
          const row = forgeRow(item, owned, materials);
          const busy = state.busy === item.id;
          return (
            <li key={item.id} className={`forge-row rarity-${item.rarity} ${row.state}`}>
              <span className="forge-name">{item.name}</span>
              <span className="forge-kind">{rarityName(item.rarity)}</span>
              <span className="forge-price">{row.text}</span>
              {row.state === "owned" ? (
                <span className="forge-owned">Owned</span>
              ) : (
                <Button
                  type="button"
                  size="1"
                  variant="soft"
                  color="gray"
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
