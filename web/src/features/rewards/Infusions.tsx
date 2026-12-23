import { Text } from "@radix-ui/themes";
import { useState } from "react";
import { classById } from "../../domain/classes";
import { listed } from "../../domain/collection";
import {
  type Hand,
  handName,
  itemMatches,
  rarityName,
  weaponKey,
  type Inventory,
} from "../../domain/rewards";
import { matches } from "../../domain/search";
import { classChoice } from "../../state/class-choice";
import { forgeState, wearGlow } from "../../state/inventory";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { ItemIcon } from "./ItemIcon";

/** The Infusions tab (ADR 0150; "weapon glows" in code and data): a weapon
 * of the class being played, and one list of every infusion to choose what
 * it wears, the owned ones first. One infusion may be worn on many weapons. */
export function Infusions({ read, query }: { read: Inventory; query: string }) {
  const playing = useStore(engine, (s) => s?.playerClass);
  const chosen = useStore(classChoice, (c) => c);
  const state = useStore(forgeState, (s) => s);
  const [picked, setPicked] = useState<Hand>("main");
  const row = classById(playing ?? chosen);
  const hands = row?.hands ?? [];
  // A class without the hand last picked shows its first one.
  const hand = hands.includes(picked) ? picked : hands[0];
  const weapon = row && hand ? weaponKey(row.id, hand) : null;
  const worn = (weapon && read.glows[weapon]) || null;
  const all = listed(read.items, "weapon_glow").filter((glow) => itemMatches(query, glow));
  const price = new Map(read.forge.map((item) => [item.id, item.materials]));
  return (
    <section className="infusions" aria-label="Infusions">
      {row && weapon ? (
        <label className="infusion-weapon">
          <span>{row.name}</span>
          <select value={hand} onChange={(event) => setPicked(event.target.value as Hand)}>
            {hands.map((each) => (
              <option key={each} value={each}>
                {handName(each, hands)}
              </option>
            ))}
          </select>
        </label>
      ) : (
        row && (
          <Text size="1" color="gray" as="p">
            The {row.name} holds no weapon to infuse.
          </Text>
        )
      )}
      <p className="inventory-status" role="status" aria-live="polite">
        {state.busy === null ? (state.error ?? "") : ""}
      </p>
      {all.length === 0 && (
        <p className="search-nothing" role="status">
          No infusion matches “{query.trim()}”.
        </p>
      )}
      <ul className="choice-list" aria-label="All infusions">
        <li hidden={!matches(query, "None")}>
          <button
            type="button"
            className="choice-row kit-button kit-choice"
            aria-label="None"
            aria-pressed={worn === null}
            disabled={!weapon || state.busy !== null}
            onClick={() => weapon && void wearGlow(weapon, null)}
          >
            <span className="choice-icon" aria-hidden="true" />
            <span className="choice-words">
              <span className="choice-name">None</span>
            </span>
          </button>
        </li>
        {all.map((glow) => {
          const materials = price.get(glow.id);
          return (
            <li key={glow.id}>
              <button
                type="button"
                className={`choice-row kit-button kit-choice rarity-${glow.rarity}`}
                aria-label={glow.owned ? glow.name : `${glow.name}, not owned`}
                aria-pressed={worn === glow.id}
                data-owned={glow.owned}
                disabled={!glow.owned || !weapon || state.busy !== null}
                onClick={() => weapon && void wearGlow(weapon, glow.id)}
              >
                <span className="choice-icon">
                  <ItemIcon item={glow} />
                </span>
                <span className="choice-words">
                  <span className="choice-name item-name">{glow.name}</span>
                  <span className="choice-detail">{rarityName(glow.rarity)}</span>
                </span>
                <span className="choice-state">
                  {worn === glow.id ? "Worn" : glow.owned ? "Owned" : "Not owned"}
                  {!glow.owned && materials !== undefined && (
                    <span className="choice-detail">
                      Forge: {materials.toLocaleString("en-US")}
                    </span>
                  )}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
