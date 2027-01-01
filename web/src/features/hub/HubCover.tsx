import { useEffect, useRef } from "react";
import { enteringHub, hubSceneReady, OUT_OF_HUB } from "../../domain/hub";
import { arrivalProgress, hubProgress } from "../../domain/loading";
import type { LinkState } from "../../domain/network";
import { matchQueue, networkLink } from "../../state/network";
import { engine, engineDownload, error } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { ProgressBar } from "../../ui/ProgressBar";
import picture1344 from "../../../../assets/ui/loading-hub-1344.webp?url";
import picture2688 from "../../../../assets/ui/loading-hub-2688.webp?url";
import { arenaReady } from "../loading/Loading";
import "../loading/loading.css";
import "./hub.css";

const NO_HUB = createStore(OUT_OF_HUB);
const PICTURE = {
  srcSet: `${picture1344} 1344w, ${picture2688} 2688w`,
  // It covers the screen, so a tall one draws it wider than itself.
  sizes: "max(100vw, 178vh)",
};
const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

/** Whether the page is on its way into a hub world. */
export function useEnteringHub(): boolean {
  const queue = useStore(matchQueue, (q) => q);
  const status = useStore(queue?.hub ?? NO_HUB, (h) => h.status);
  const link = useStore(networkLink, (l) => l);
  const state = useStore(link?.state ?? NO_LINK, (s) => s);
  const drawn = useStore(engine, hubSceneReady);
  return enteringHub(status, link ? state : null, drawn);
}

/** Covers the scene while the page enters a hub world (after the launcher
 * page's Enter, or leaving a match), so the practice arena or the match
 * just left never shows in between (`enteringHub`), and until the town has
 * loaded and warmed, so turning the camera there does not stutter. */
export function HubCover() {
  const entering = useEnteringHub();
  const failure = useStore(error, (e) => e);
  // Fetched before it is needed, so the cover never shows without it.
  useEffect(() => {
    const ahead = new Image();
    ahead.fetchPriority = "low";
    ahead.sizes = PICTURE.sizes;
    ahead.srcset = PICTURE.srcSet;
  }, []);
  return entering && !failure ? <Arrival /> : null;
}

/** The hub's loading screen. Entered before the game itself has started, it
 * stands in for that loading screen too, and its one bar runs through both. */
function Arrival() {
  // The whole snapshot, not a fresh object from a selector: the store
  // compares what it selects by identity.
  const scene = useStore(engine, (s) => s);
  const download = useStore(engineDownload, (d) => d);
  const cold = useRef(!arenaReady(scene)).current;
  return (
    <div className="hub-cover hub-arrival" role="status">
      <img
        className="hub-arrival-picture"
        src={picture1344}
        {...PICTURE}
        alt=""
        draggable={false}
      />
      <div className="loading-panel">
        <span className="loading-brand">Arena Prototype</span>
        <h1>Entering the hub</h1>
        <ProgressBar
          progress={cold ? arrivalProgress(download, scene) : hubProgress(scene)}
          label="Entering the hub"
        />
      </div>
    </div>
  );
}
