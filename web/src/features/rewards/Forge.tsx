import { useState } from "react";
import {
  forgeOrder,
  forgeRow,
  itemMatches,
  rarityName,
  type Inventory,
} from "../../domain/rewards";
import { craft, forgeState } from "../../state/inventory";
import { useStore } from "../../state/store";
import { ItemIcon } from "./ItemIcon";
import "./rewards.css";

const number = new Intl.NumberFormat("en-US");

/** What the hub forge's window holds (ADRs 0150, 0193): one list of the infusions it
 * makes, the owned ones first, then by price; below it the wallet and the
 * button that forges the chosen one. */
export function Forge({ read, query }: { read: Inventory; query: string }) {
  const state = useStore(forgeState, (s) => s);
  const [picked, setPicked] = useState<string | null>(null);
  const owned = new Set(read.items.map((item) => item.id));
  const materials = read.wallet.materials;
  const made = forgeOrder(read.forge, owned).filter((item) => itemMatches(query, item));
  const chosen = made.find((item) => item.id === picked);
  const row = chosen && forgeRow(chosen, owned, materials);
  return (
    <section className="forge" aria-label="Forge">
      <div className="forge-list kit-above-divider">
        {made.length === 0 && (
          <p className="search-nothing" role="status">
            {query.trim() ? `No infusion matches “${query.trim()}”.` : "The forge is cold."}
          </p>
        )}
        <ul className="choice-list">
          {made.map((item) => {
            const has = owned.has(item.id);
            return (
              <li key={item.id}>
                <button
                  type="button"
                  className={`choice-row kit-button kit-choice rarity-${item.rarity}`}
                  aria-label={`${item.name}, ${has ? "owned" : `${number.format(item.materials)} Materials`}`}
                  aria-pressed={item.id === picked}
                  onClick={() => {
                    setPicked(item.id);
                    // What the last one said is not about this one.
                    if (forgeState.get().busy === null)
                      forgeState.set({ busy: null, made: null, error: null });
                  }}
                >
                  <span className="choice-icon">
                    <ItemIcon item={item} />
                  </span>
                  <span className="choice-words">
                    <span className="choice-name item-name">{item.name}</span>
                    <span className="choice-detail">{rarityName(item.rarity)}</span>
                  </span>
                  <span
                    className="choice-state forge-price"
                    data-short={!has && materials < item.materials}
                  >
                    {has ? "Owned" : number.format(item.materials)}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </div>
      <div className="forge-anvil kit-divided">
        <p className="forge-result" role="status" aria-live="polite">
          {state.busy !== null
            ? ""
            : state.made
              ? `Forged ${state.made.name}`
              : (state.error ??
                (row?.short ? `${number.format(row.short)} more Materials needed` : ""))}
        </p>
        <dl className="inventory-wallet">
          <div>
            <dt>Materials</dt>
            <dd>{number.format(materials)}</dd>
          </div>
        </dl>
        <button
          type="button"
          className="kit-button kit-ornate forge-make"
          disabled={row?.state !== "ready" || state.busy !== null}
          onClick={() => chosen && void craft(chosen.id)}
        >
          {chosen && state.busy === chosen.id ? "Forging" : "Forge"}
        </button>
      </div>
    </section>
  );
}
