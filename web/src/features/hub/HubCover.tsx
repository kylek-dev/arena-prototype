import { enteringHub, OUT_OF_HUB } from "../../domain/hub";
import type { LinkState } from "../../domain/network";
import { matchQueue, networkLink } from "../../state/network";
import { engine } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import "./hub.css";

const NO_HUB = createStore(OUT_OF_HUB);
const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

/** Covers the scene while the page enters a hub world (after the launcher
 * page's Enter, or leaving a match), so the practice arena or the match
 * just left never shows in between (`enteringHub`). */
export function HubCover() {
  const queue = useStore(matchQueue, (q) => q);
  const status = useStore(queue?.hub ?? NO_HUB, (h) => h.status);
  const link = useStore(networkLink, (l) => l);
  const state = useStore(link?.state ?? NO_LINK, (s) => s);
  const drawn = useStore(engine, (s) => Boolean(s?.hub));
  if (!enteringHub(status, link ? state : null, drawn)) return null;
  return (
    <div className="hub-cover" role="status">
      <p>Entering the hub…</p>
    </div>
  );
}
