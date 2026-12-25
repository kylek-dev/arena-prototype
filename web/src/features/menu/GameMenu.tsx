import { inMatch as inMatchOf } from "../../domain/network";
import { Text } from "@radix-ui/themes";
import { Button } from "../../ui/Button";
import { setMode, setPanel, selectedLayout } from "../../state/session";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { useAdminPanelAllowed } from "../admin/access";
import { returnToLauncher } from "../../state/appearance";
import { leaveHub } from "../../runtime/hub";
import { networkLink } from "../../state/network";
import { createStore } from "../../state/store";
import type { LinkState } from "../../domain/network";
import { adminWindowVisible, characterWindowVisible } from "../../state/windows";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

export function GameMenu() {
  const link = useStore(networkLink, (l) => l);
  const inMatch = useStore(link?.state ?? NO_LINK, inMatchOf);
  const inWorld = useStore(engine, (s) => Boolean(s?.hub && !s.proving));
  const proving = useStore(engine, (s) => Boolean(s?.proving));
  const seat = useStore(link?.state ?? NO_LINK, (s) => s.status?.seat ?? null);
  const statusSpectator = useStore(link?.state ?? NO_LINK, (s) => Boolean(s.status?.spectator));
  const engineSpectating = useStore(engine, (s) => Boolean(s?.spectating));
  const spectating = statusSpectator || engineSpectating;

  const remembered = !inMatch ? link?.remembered() : null;
  const adminPanel = useAdminPanelAllowed();
  return (
    <div className="stack game-menu">
      <Text size="2" color="gray" align="center">
        {inMatch
          ? spectating
            ? "Spectating"
            : `Network match${seat === null ? "" : `, seat ${seat + 1}`}`
          : inWorld
            ? "Hub"
            : proving
              ? "Proving Ground"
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
      {adminPanel && (
        <Button
          size="3"
          variant="surface"
          color="gray"
          onClick={() => {
            setPanel(null);
            adminWindowVisible.set(true);
          }}
        >
          Admin panel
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
    </div>
  );
}
