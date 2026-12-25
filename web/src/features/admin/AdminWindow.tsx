import { Tabs } from "@radix-ui/themes";
import { useEffect, useState } from "react";
import { proving, watchProving, type ProvingState } from "../../state/proving";
import { useStore } from "../../state/store";
import { adminTab, adminWindowVisible, type AdminTab } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import "../settings/settings.css";
import "./admin.css";
import { CombatTab } from "./CombatTab";
import { OverlaysTab } from "./OverlaysTab";
import { PlayerTab, UnitsTab } from "./UnitTabs";
import { EnterButton, Tools, ZoneTab } from "./ZoneTab";

const TABS: { id: AdminTab; label: string }[] = [
  { id: "zone", label: "Zone" },
  { id: "player", label: "Player" },
  { id: "units", label: "Units" },
  { id: "overlays", label: "Overlays" },
  { id: "combat", label: "Combat" },
];

function Tab({ tab, state }: { tab: AdminTab; state: ProvingState }) {
  switch (tab) {
    case "zone":
      return <ZoneTab state={state} />;
    case "overlays":
      return <OverlaysTab state={state} />;
    case "combat":
      return <CombatTab state={state} />;
    default:
      if (!state.zone) return <EnterButton state={state} />;
      return tab === "player" ? <PlayerTab state={state} /> : <UnitsTab state={state} />;
  }
}

/** The admin panel (ADR 0194): the Proving Ground, its switches and units,
 * overlays and readouts, the map editor and diagnostics. */
export function AdminWindow() {
  const tab = useStore(adminTab, (t) => t);
  const state = useStore(proving, (s) => s);
  const [slow, setSlow] = useState(false);
  useEffect(watchProving, []);
  useEffect(() => {
    if (state) return;
    const timer = setTimeout(() => setSlow(true), 2_000);
    return () => clearTimeout(timer);
  }, [state]);
  return (
    <DockWindow
      title="Admin panel"
      keyboardOwner={false}
      close={() => adminWindowVisible.set(false)}
      className="admin-window kit-tabbed"
    >
      <Tabs.Root
        className="play-tabs admin-tabs"
        value={tab}
        onValueChange={(value) => adminTab.set(value as AdminTab)}
      >
        <Tabs.List className="play-tabs-list kit-tabs" aria-label="Admin panel" size="1">
          {TABS.map((entry) => (
            <Tabs.Trigger key={entry.id} value={entry.id} className="kit-tab">
              <span className="kit-tab-label">{entry.label}</span>
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        <Tabs.Content value={tab} className="play-tab-panel admin-panel kit-above-divider">
          {state ? (
            <Tab tab={tab} state={state} />
          ) : (
            slow && <p className="play-status">The game engine is not running.</p>
          )}
          {tab === "zone" && <Tools />}
        </Tabs.Content>
      </Tabs.Root>
    </DockWindow>
  );
}
