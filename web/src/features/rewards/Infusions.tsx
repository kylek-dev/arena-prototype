import { Text } from "@radix-ui/themes";
import { classById } from "../../domain/classes";
import { listed } from "../../domain/collection";
import { handName, itemMatches, rarityName, weaponKey, type Inventory } from "../../domain/rewards";
import { matches } from "../../domain/search";
import { classChoice } from "../../state/class-choice";
import { forgeState, infusionHands, wearGlow } from "../../state/inventory";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { ItemIcon } from "./ItemIcon";

/** The Infusions tab (ADR 0150; "weapon glows" in code and data): which
 * weapons of the class being played, both at first, and under it, scrolling
 * alone, one list of every infusion to choose what they wear, the owned ones
 * first. One infusion may be worn on many weapons. */
export function Infusions({ read, query }: { read: Inventory; query: string }) {
  const playing = useStore(engine, (s) => s?.playerClass);
  const chosen = useStore(classChoice, (c) => c);
  const state = useStore(forgeState, (s) => s);
  const picked = useStore(infusionHands, (h) => h);
  const row = classById(playing ?? chosen);
  const hands = row?.hands ?? [];
  // A class without the hand last picked dresses all it has.
  const chosenHands = hands.filter((hand) => hand === picked);
  const weapons = row
    ? (chosenHands.length ? chosenHands : hands).map((hand) => weaponKey(row.id, hand))
    : [];
  const onEvery = (glow: string | null) =>
    weapons.length > 0 && weapons.every((weapon) => (read.glows[weapon] ?? null) === glow);
  /** Where `glow` is worn, in words: "Both hands", "Left hand". */
  const wornOn = (glow: string) => {
    const on = row ? hands.filter((hand) => read.glows[weaponKey(row.id, hand)] === glow) : [];
    if (!on[0]) return null;
    if (hands.length === 1) return "Worn";
    return on.length > 1 ? "Both hands" : handName(on[0], hands);
  };
  const all = listed(read.items, "weapon_glow").filter((glow) => itemMatches(query, glow));
  const price = new Map(read.forge.map((item) => [item.id, item.materials]));
  return (
    <section className="infusions" aria-label="Infusions">
      {row && hands.length === 0 && (
        <Text size="1" color="gray" as="p">
          The {row.name} has no weapon to infuse.
        </Text>
      )}
      {hands.length > 1 && (
        <div className="infusion-hands kit-well" role="group" aria-label="Weapons to infuse">
          {(["both", ...hands] as const).map((each) => (
            <button
              key={each}
              type="button"
              className="kit-pick"
              aria-pressed={each === "both" ? weapons.length > 1 : chosenHands.includes(each)}
              onClick={() => infusionHands.set(each)}
            >
              {each === "both" ? "Both hands" : handName(each, hands)}
            </button>
          ))}
        </div>
      )}
      <p className="inventory-status" role="status" aria-live="polite">
        {state.busy === null ? (state.error ?? "") : ""}
      </p>
      <div
        className="infusion-list kit-above-divider"
        onScroll={({ currentTarget: list }) =>
          list.style.setProperty("--faded", `${Math.min(36, Math.max(0, list.scrollTop))}px`)
        }
      >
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
              aria-pressed={onEvery(null)}
              disabled={weapons.length === 0}
              onClick={() => void wearGlow(weapons, null)}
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
                  aria-pressed={onEvery(glow.id)}
                  data-owned={glow.owned}
                  disabled={!glow.owned || weapons.length === 0}
                  onClick={() => void wearGlow(weapons, glow.id)}
                >
                  <span className="choice-icon">
                    <ItemIcon item={glow} />
                  </span>
                  <span className="choice-words">
                    <span className="choice-name item-name">{glow.name}</span>
                    <span className="choice-detail">{rarityName(glow.rarity)}</span>
                  </span>
                  <span className="choice-state">
                    {wornOn(glow.id) ??
                      (glow.owned
                        ? "Owned"
                        : materials === undefined
                          ? "Not owned"
                          : `${materials.toLocaleString("en-US")} Materials`)}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </div>
    </section>
  );
}
