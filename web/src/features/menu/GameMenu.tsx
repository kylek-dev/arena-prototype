import { inMatch as inMatchOf } from "../../domain/network";
import { Text } from "@radix-ui/themes";
import { Button } from "../../ui/Button";
import { setMode, setPanel, selectedLayout } from "../../state/session";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { debugEnabled, diagnosticsVisible } from "../../runtime/diagnostics";
import { mapEditorVisible } from "../../state/map-editor";
import { useMapEditorAllowed } from "../map-editor/access";
import { returnToLauncher } from "../../state/appearance";
import { leaveHub } from "../../runtime/hub";
import { networkLink } from "../../state/network";
import { createStore } from "../../state/store";
import type { LinkState } from "../../domain/network";
import { characterWindowVisible } from "../../state/windows";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

export function GameMenu() {
  const link = useStore(networkLink, (l) => l);
  const inMatch = useStore(link?.state ?? NO_LINK, inMatchOf);
  const inWorld = useStore(engine, (s) => Boolean(s?.hub));
  const seat = useStore(link?.state ?? NO_LINK, (s) => s.status?.seat ?? null);
  const statusSpectator = useStore(link?.state ?? NO_LINK, (s) => Boolean(s.status?.spectator));
  const engineSpectating = useStore(engine, (s) => Boolean(s?.spectating));
  const spectating = statusSpectator || engineSpectating;

  const remembered = !inMatch ? link?.remembered() : null;
  // Admins only (decided 2026-11-26); the door keeps map storage admin-only too.
  const mapEditor = useMapEditorAllowed();
  return (
    <div className="stack game-menu">
      <Text size="2" color="gray" align="center">
        {inMatch
          ? spectating
            ? "Spectating"
            : `Network match${seat === null ? "" : `, seat ${seat + 1}`}`
          : inWorld
            ? "Hub"
            : "Practice"}
      </Text>
      <Button size="3" className="kit-ornate" onClick={() => setPanel(null)}>
        Resume
      </Button>
      {inWorld && (
        <Button
          size="3"
          variant="surface"
          color="gray"
          onClick={() => {
            setPanel(null);
            leaveHub();
          }}
        >
          Leave the hub
        </Button>
      )}
      {inMatch && link && (
        <Button
          size="3"
          variant="surface"
          color="red"
          onClick={() => {
            setPanel(null);
            link.leave();
          }}
        >
          Leave match
        </Button>
      )}
      {remembered && link && (
        <Button
          size="3"
          variant="surface"
          color="gray"
          onClick={() => {
            setPanel(null);
            link.join(remembered);
          }}
        >
          Rejoin last match
        </Button>
      )}
      {/* The account, friends and party invitations live outside the game. */}
      {!inMatch && (
        <Button
          size="3"
          variant="surface"
          color="gray"
          onClick={() => {
            // Out of the hub too: the launcher page is outside the game.
            leaveHub();
            returnToLauncher();
          }}
        >
          Launcher page
        </Button>
      )}
      <Button
        size="3"
        variant="surface"
        color="gray"
        onClick={() => {
          setPanel(null);
          characterWindowVisible.set(true);
        }}
      >
        Character
      </Button>
      <Button size="3" variant="surface" color="gray" onClick={() => setPanel("settings")}>
        Settings
      </Button>
      {mapEditor && (
        <Button
          size="3"
          variant="surface"
          color="gray"
          onClick={() => {
            setPanel(null);
            mapEditorVisible.set(true);
          }}
        >
          Map editor
        </Button>
      )}
      {!spectating && (
        <>
          <Button
            size="3"
            variant="surface"
            color="gray"
            onClick={() => {
              selectedLayout.set(null);
              setMode("layout");
            }}
          >
            Edit layout
          </Button>
          <Button size="3" variant="surface" color="gray" onClick={() => setMode("quick")}>
            Quick binding
          </Button>
        </>
      )}
      {debugEnabled && (
        <Button
          size="3"
          variant="surface"
          color="gray"
          onClick={() => diagnosticsVisible.set(!diagnosticsVisible.get())}
        >
          Toggle diagnostics
        </Button>
      )}
    </div>
  );
}
