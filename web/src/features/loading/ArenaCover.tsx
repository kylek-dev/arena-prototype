import { arenaCovered, arenaWanted } from "../../domain/arena";
import { OUT_OF_HUB } from "../../domain/hub";
import { mapProgress } from "../../domain/loading";
import type { LinkState } from "../../domain/network";
import { beforeMatch, customizerVisible } from "../../state/appearance";
import { matchQueue, networkLink, remoteHandles } from "../../state/network";
import { engine } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { ProgressBar } from "../../ui/ProgressBar";
import "./loading.css";
import "../hub/hub.css";
import "./arena-cover.css";

const NO_HUB = createStore(OUT_OF_HUB);
const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

/** Covers the scene while an arena map loads (ADR 0201): on entering a
 * match, with who has loaded, and on entering practice or the character
 * maker. The match waits for its players behind it. */
export function ArenaCover() {
  const queue = useStore(matchQueue, (q) => q);
  const hub = useStore(queue?.hub ?? NO_HUB, (h) => h.status);
  const connection = useStore(networkLink, (l) => l);
  const state = useStore(connection?.state ?? NO_LINK, (s) => s);
  const prematch = useStore(beforeMatch, (v) => v);
  const customizing = useStore(customizerVisible, (v) => v);
  const handles = useStore(remoteHandles, (h) => h);
  const scene = useStore(engine, (s) => s);
  const link = connection ? state : null;
  const wanted = arenaWanted({ hub, link, prematch, customizing });
  // The Proving Ground stands on ground of its own.
  if (scene?.proving) return null;
  if (!arenaCovered(wanted, link, scene?.startup?.map)) return null;
  const name = scene?.startup?.map?.name ?? "Loading the arena";
  const loaded = link?.status?.loading?.loaded ?? [];
  return (
    <div className="hub-cover arena-cover" role="status">
      <div className="loading-panel">
        <span className="loading-brand">Arena Prototype</span>
        <h1>{name}</h1>
        {loaded.length > 0 && (
          <div className="arena-cover-teams">
            {[0, 1].map((team) => (
              <ul key={team} aria-label={team === 0 ? "Your team" : "Enemy team"}>
                {loaded.map(
                  (ready, unit) =>
                    unit % 2 === team && (
                      <li key={unit} data-loaded={ready}>
                        <span>{handles?.[unit] ?? `Player ${unit + 1}`}</span>
                        <span>{ready ? "Ready" : "Loading"}</span>
                      </li>
                    ),
                )}
              </ul>
            ))}
          </div>
        )}
        <ProgressBar progress={mapProgress(scene)} label={name} />
      </div>
    </div>
  );
}
