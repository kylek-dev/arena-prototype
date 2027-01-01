import type { Snapshot } from "../../bridge/snapshot";
import { arenaProgress } from "../../domain/loading";
import { engine, engineDownload, error } from "../../state/session";
import { useStore } from "../../state/store";
import { useEnteringHub } from "../hub/HubCover";
import { ProgressBar } from "../../ui/ProgressBar";

/** Whether the arena has started and settled. The client keeps rendering
 * behind the loading overlay until its GPU warmup settles, so play does not
 * begin with shader-compile and upload hitches. */
export function arenaReady(state: Snapshot | null): boolean {
  if (!state) return false;
  return state.startup
    ? state.startup.ready
    : state.frames > 10 &&
        ["ready", "failed", "placeholder"].includes(state.character.status ?? "");
}

export function Loading() {
  const toHub = useEnteringHub();
  const state = useStore(engine, (s) => s);
  const download = useStore(engineDownload, (d) => d);
  const failure = useStore(error, (s) => s);
  const characterStatus = state?.character.status;
  const ready = arenaReady(state);

  if (ready && !failure) {
    return characterStatus === "failed" ? (
      <p id="model-notice" className="model-notice kit-plate" role="status">
        Your character could not be loaded. A stand-in is shown.
      </p>
    ) : null;
  }

  // On the way to the hub its own screen shows this progress (HubCover.tsx).
  if (toHub && !failure) return null;

  return (
    <section id="loading" className="loading" aria-label="Arena startup" data-keyboard-owner="true">
      <div className="loading-panel">
        <span className="loading-brand">Arena Prototype</span>
        <h1>Loading the arena</h1>
        {failure ? (
          <>
            <p id="loading-message" role="alert">
              {failure}
            </p>
            <button type="button" onClick={() => location.reload()}>
              Reload
            </button>
          </>
        ) : (
          <ProgressBar progress={arenaProgress(download, state)} label="Loading the arena" />
        )}
      </div>
    </section>
  );
}
