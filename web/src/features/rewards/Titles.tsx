import {
  itemMatches,
  rarityName,
  titledName,
  titlePosition,
  type Inventory,
} from "../../domain/rewards";
import { listed } from "../../domain/collection";
import { matches } from "../../domain/search";
import { equipTitle, forgeState } from "../../state/inventory";
import { useStore } from "../../state/store";
import { TitledName } from "./TitledName";

/** The Titles tab (ADR 0153): every title as it reads with the
 * player's name, the owned ones first; one of those worn, or none. The title shows with the name above
 * the head, never on unit frames. */
export function Titles({ read, name, query }: { read: Inventory; name: string; query: string }) {
  const state = useStore(forgeState, (s) => s);
  const titles = listed(read.items, "title");
  const worn = titles.find((title) => title.owned && title.id === read.equippedTitle) ?? null;
  const found = titles.filter((title) => itemMatches(query, title));
  const busy = state.busy !== null;
  // The rows stay enabled while the door answers, or all of them would flash;
  // `equipTitle` takes no second choice until then.
  return (
    <section className="titles" aria-label="Titles">
      <div className="title-preview kit-well">
        <span className="inventory-section-title">Shown as</span>
        <span className="title-preview-name" data-testid="title-preview">
          <TitledName name={name} title={worn} />
        </span>
      </div>
      {found.length === 0 && (
        <p className="search-nothing" role="status">
          No title matches “{query.trim()}”.
        </p>
      )}
      <ul className="title-list" aria-label="All titles">
        <li hidden={!matches(query, "None")}>
          <button
            type="button"
            className="title-choice kit-button kit-choice"
            aria-label={`None: ${name}`}
            aria-pressed={worn === null}
            onClick={() => void equipTitle(null)}
          >
            <span className="title-choice-name">None</span>
            <span className="title-choice-detail">{name}</span>
          </button>
        </li>
        {found.map((title) => (
          <li key={title.id}>
            <button
              type="button"
              className="title-choice kit-button kit-choice"
              aria-pressed={worn?.id === title.id}
              aria-label={`${title.name}: ${titledName(name, title)}${title.owned ? "" : ", not owned"}`}
              data-owned={title.owned}
              disabled={!title.owned}
              onClick={() => void equipTitle(title.id)}
            >
              <span className="title-choice-name">
                <TitledName name={name} title={title} />
              </span>
              <span className="title-choice-detail">
                {rarityName(title.rarity)} ·{" "}
                {titlePosition(title) === "prefix" ? "before the name" : "after the name"}
                {!title.owned && " · Not owned"}
              </span>
            </button>
          </li>
        ))}
      </ul>
      <p className="inventory-status" role="status" aria-live="polite">
        {busy ? "" : (state.error ?? "")}
      </p>
    </section>
  );
}
