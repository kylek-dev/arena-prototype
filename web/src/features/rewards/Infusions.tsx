import { Text } from "@radix-ui/themes";
import { classById } from "../../domain/classes";
import {
  handName,
  kindAbout,
  ownedGlows,
  rarityName,
  weaponKey,
  type Inventory,
} from "../../domain/rewards";
import { classChoice } from "../../state/class-choice";
import { forgeState, wearGlow } from "../../state/inventory";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { Hint, TooltipCard } from "../../ui/Tooltip";
import { ItemIcon } from "./ItemIcon";

/** The Infusions tab (ADR 0150; "weapon glows" in code and data): the
 * infusion worn in each hand of the class being played, any owned one or
 * none, chosen from icon tiles; one infusion may be worn on many weapons.
 * Below, every owned infusion with its name. */
export function Infusions({ read }: { read: Inventory }) {
  const playing = useStore(engine, (s) => s?.playerClass);
  const chosen = useStore(classChoice, (c) => c);
  const state = useStore(forgeState, (s) => s);
  const row = classById(playing ?? chosen);
  const owned = ownedGlows(read.items);
  return (
    <section className="infusions" aria-label="Infusions">
      {row && <h3 className="inventory-section-title">Worn by the {row.name}</h3>}
      {!row ? null : row.hands.length === 0 ? (
        <Text size="1" color="gray" as="p">
          The {row.name} holds no weapon to infuse.
        </Text>
      ) : owned.length === 0 ? (
        <Text size="1" color="gray" as="p">
          No infusions yet. Win one in a match or make one at the forge.
        </Text>
      ) : (
        row.hands.map((hand) => {
          const weapon = weaponKey(row.id, hand);
          const worn = read.glows[weapon] ?? null;
          const label = handName(hand, row.hands);
          const wornName = owned.find((glow) => glow.id === worn)?.name ?? "None";
          return (
            <div key={hand} className="infusion-hand kit-well" role="group" aria-label={label}>
              <div className="infusion-hand-head">
                <span className="infusion-hand-name">{label}</span>
                <span className="infusion-hand-worn">{wornName}</span>
              </div>
              <div className="infusion-tiles">
                <button
                  type="button"
                  className="infusion-choice kit-slot none"
                  aria-label="None"
                  aria-pressed={worn === null}
                  disabled={state.busy !== null}
                  onClick={() => void wearGlow(weapon, null)}
                >
                  <span className="infusion-none" aria-hidden="true">
                    None
                  </span>
                </button>
                {owned.map((glow) => (
                  <Hint
                    key={glow.id}
                    className="kit-tooltip"
                    text={<TooltipCard title={glow.name} footer={rarityName(glow.rarity)} />}
                  >
                    <button
                      type="button"
                      className={`infusion-choice kit-slot rarity-${glow.rarity}`}
                      aria-label={glow.name}
                      aria-pressed={worn === glow.id}
                      disabled={state.busy !== null}
                      onClick={() => void wearGlow(weapon, glow.id)}
                    >
                      <ItemIcon item={glow} />
                    </button>
                  </Hint>
                ))}
              </div>
            </div>
          );
        })
      )}
      <p className="inventory-status" role="status" aria-live="polite">
        {state.busy === null ? (state.error ?? "") : ""}
      </p>
      {owned.length > 0 && (
        <>
          <h3 className="inventory-section-title">Owned</h3>
          <ul className="item-rows" aria-label="Owned infusions">
            {owned.map((glow) => (
              <li key={glow.id} className={`item-row kit-well rarity-${glow.rarity}`}>
                <ItemIcon item={glow} />
                <span className="item-name">{glow.name}</span>
                <span className="item-kind">{rarityName(glow.rarity)}</span>
              </li>
            ))}
          </ul>
          <Text size="1" color="gray" as="p">
            {kindAbout("weapon_glow")}
          </Text>
        </>
      )}
    </section>
  );
}
