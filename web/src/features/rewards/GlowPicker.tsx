import { Text } from "@radix-ui/themes";
import { classById } from "../../domain/classes";
import { handName, ownedGlows, weaponKey, type Inventory } from "../../domain/rewards";
import { classChoice } from "../../state/class-choice";
import { forgeState, wearGlow } from "../../state/inventory";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";

/** The weapon glow worn in each hand of the class being played (ADR
 * 0150): any owned glow, or none. One glow may be worn on many weapons. */
export function GlowPicker({ read }: { read: Inventory }) {
  const playing = useStore(engine, (s) => s?.playerClass);
  const chosen = useStore(classChoice, (c) => c);
  const busy = useStore(forgeState, (s) => s.busy);
  const row = classById(playing ?? chosen);
  if (!row) return null;
  const glows = ownedGlows(read.items);
  return (
    <section className="glow-picker" aria-label="Weapon glows">
      <h3>Weapon glows · {row.name}</h3>
      {row.hands.length === 0 ? (
        <Text size="1" color="gray" as="p">
          The {row.name} holds no weapon to wear a glow on.
        </Text>
      ) : glows.length === 0 ? (
        <Text size="1" color="gray" as="p">
          No glows yet. Win one in a match or make one at the forge.
        </Text>
      ) : (
        row.hands.map((hand) => {
          const weapon = weaponKey(row.id, hand);
          return (
            <label key={hand} className="play-field glow-picker-hand">
              <span>{handName(hand, row.hands)}</span>
              <select
                value={read.glows[weapon] ?? ""}
                disabled={busy !== null}
                onChange={(event) => void wearGlow(weapon, event.target.value || null)}
              >
                <option value="">None</option>
                {glows.map((glow) => (
                  <option key={glow.id} value={glow.id}>
                    {glow.name}
                  </option>
                ))}
              </select>
            </label>
          );
        })
      )}
    </section>
  );
}
