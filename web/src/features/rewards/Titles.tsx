import { Text } from "@radix-ui/themes";
import {
  ownedTitles,
  rarityName,
  titledName,
  titlePosition,
  type Inventory,
} from "../../domain/rewards";
import { equipTitle, forgeState } from "../../state/inventory";
import { useStore } from "../../state/store";
import { TitledName } from "./TitledName";

/** The Titles tab (ADR 0153): every owned title as it reads with the
 * player's name, one worn or none. The title shows with the name above
 * the head, never on unit frames. */
export function Titles({ read, name }: { read: Inventory; name: string }) {
  const state = useStore(forgeState, (s) => s);
  const titles = ownedTitles(read.items);
  const worn = titles.find((title) => title.id === read.equippedTitle) ?? null;
  const busy = state.busy !== null;
  return (
    <section className="titles" aria-label="Titles">
      <div className="title-preview kit-well">
        <span className="inventory-section-title">Shown as</span>
        <span className="title-preview-name" data-testid="title-preview">
          <TitledName name={name} title={worn} />
        </span>
      </div>
      {titles.length === 0 ? (
        <Text size="2" color="gray" as="p" role="status">
          No titles yet. Finished queue matches can drop them.
        </Text>
      ) : (
        <ul className="title-list" aria-label="Owned titles">
          <li>
            <button
              type="button"
              className="title-choice kit-button kit-choice"
              aria-label={`None: ${name}`}
              aria-pressed={worn === null}
              disabled={busy}
              onClick={() => void equipTitle(null)}
            >
              <span className="title-choice-name">None</span>
              <span className="title-choice-detail">{name}</span>
            </button>
          </li>
          {titles.map((title) => (
            <li key={title.id}>
              <button
                type="button"
                className="title-choice kit-button kit-choice"
                aria-pressed={worn?.id === title.id}
                aria-label={`${title.name}: ${titledName(name, title)}`}
                disabled={busy}
                onClick={() => void equipTitle(title.id)}
              >
                <span className="title-choice-name">
                  <TitledName name={name} title={title} />
                </span>
                <span className="title-choice-detail">
                  {rarityName(title.rarity)} ·{" "}
                  {titlePosition(title) === "prefix" ? "before the name" : "after the name"}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <p className="inventory-status" role="status" aria-live="polite">
        {busy ? "" : (state.error ?? "")}
      </p>
    </section>
  );
}
