import { useEffect, useLayoutEffect } from "react";
import { TooltipProvider } from "../ui/Tooltip";
import { Theme } from "@radix-ui/themes";
import { Frames } from "../features/unit-frames/Frames";
import { UnitMenu } from "../features/unit-frames/UnitMenu";
import { ControlAlert } from "../features/auras/ControlAlert";
import { PerformanceDisplay } from "../features/performance/PerformanceDisplay";
import { PlayerAuras } from "../features/auras/PlayerAuras";
import { PlayerCastBar } from "../features/cast-bar/PlayerCastBar";
import { Nameplates } from "../features/nameplates/Nameplates";
import { CombatText } from "../features/combat-text/CombatText";
import { CombatLogPanel } from "../features/combat-log/CombatLogPanel";
import { DeathRecap } from "../features/combat-log/DeathRecap";
import { UnitTooltip } from "../features/unit-frames/UnitTooltip";
import { ActionBars } from "../features/action-bars/ActionBars";
import { SpellDragPreview } from "../features/spellbook/SpellDragPreview";
import { Settings } from "../features/settings/Settings";
import { GameMenu } from "../features/menu/GameMenu";
import { QuickBinding } from "../features/keybindings/QuickBinding";
import { BindingConflict } from "../features/keybindings/BindingsEditor";
import { LayoutToolbar } from "../features/layout-editor/LayoutSettings";
import { LayoutGrid } from "../features/layout-editor/LayoutGrid";
import { CombatErrors } from "../features/combat-errors/CombatErrors";
import { MatchStatus } from "../features/match-status/MatchStatus";
import { RoundClock } from "../features/round-clock/RoundClock";
import { MatchCountdown } from "../features/round-clock/MatchCountdown";
import { PreparationCountdown } from "../features/round-clock/PreparationCountdown";
import { Scoreboard } from "../features/scoreboard/Scoreboard";
import { CustomLobby } from "../features/custom-lobby/CustomLobby";
import { SpectatorHud } from "../features/spectator/SpectatorHud";
import { MatchReady } from "../features/queue/MatchReady";
import { ProgressNotices } from "../features/rewards/ProgressNotices";
import { InvitePrompt } from "../features/friends/InvitePrompt";
import { ChatBox } from "../features/chat/ChatBox";
import { Launcher } from "../features/launcher/Launcher";
import { CenterPanel } from "../features/center/CenterPanel";
import { WindowDock } from "../features/launcher/WindowDock";
import { QueueBar } from "../features/queue/QueueBar";
import { Loading } from "../features/loading/Loading";
import { HubCover } from "../features/hub/HubCover";
import { ArenaCover } from "../features/loading/ArenaCover";
import { Diagnostics } from "../features/diagnostics/Diagnostics";
import { MapEditor } from "../features/map-editor/MapEditor";
import { Customizer } from "../features/customizer/Customizer";
import { StationPrompt } from "../features/stations/StationPrompt";
import { StealthTint } from "../features/stealth/StealthTint";
import { beforeMatch, customizerVisible } from "../state/appearance";
import { LauncherPage } from "../features/launcher-page/LauncherPage";
import { Modal } from "../ui/Dialog";
import {
  customLobbyVisible,
  draggingSpell,
  engine,
  interaction,
  scoreboardVisible,
  setPanel,
} from "../state/session";
import { closeLauncherWindows } from "../state/windows";
import { saveMessage, useConfigSelector } from "../state/config";
import { useStore } from "../state/store";
import { pendingBinding } from "../state/binding-capture";

export function App() {
  const mode = useStore(interaction, (s) => s);
  const save = useStore(saveMessage, (s) => s);
  const pending = useStore(pendingBinding, (s) => s);
  const dragging = useStore(draggingSpell, (s) => s);
  const customizing = useStore(customizerVisible, (s) => s);
  const lobby = useStore(beforeMatch, (s) => s);
  const spectating = useStore(engine, (s) => Boolean(s?.spectating));
  const lobbyOpen = useStore(customLobbyVisible, (v) => v);
  const boardOpen = useStore(scoreboardVisible, (v) => v);
  // A hub world (ADR 0057) has the whole HUD; only rounds are missing.
  const inHub = useStore(engine, (s) => Boolean(s?.hub));
  // The Play and Friends windows belong to the arena: a full-screen overlay
  // (customizer, launcher page, custom lobby, scoreboard) closes them.
  useEffect(() => {
    if (customizing || lobby || lobbyOpen || boardOpen) closeLauncherWindows();
  }, [customizing, lobby, lobbyOpen, boardOpen]);
  useEffect(() => {
    if (!spectating) return;
    const current = interaction.get();
    if (current.panel === "spellbook" || current.layout || current.quick || current.capture) {
      interaction.set({
        ...current,
        panel: current.panel === "spellbook" ? null : current.panel,
        layout: false,
        quick: false,
        capture: null,
      });
    }
  }, [spectating]);
  const uiScale = useConfigSelector((c) => c.uiScale);
  // On the page itself, so that menus and tooltips outside the theme follow.
  const font = useConfigSelector((c) => c.font);
  useLayoutEffect(() => {
    document.documentElement.dataset.font = font;
  }, [font]);
  const title = mode.panel === "menu" ? "Game menu" : "Settings";

  return (
    <Theme
      id="overlay-theme"
      className="overlay-theme"
      appearance="dark"
      accentColor="gold"
      grayColor="slate"
      radius="medium"
      panelBackground="solid"
      // The interface scale: HUD frames multiply it into their own scale,
      // nameplates and dock windows read --ui-scale, and Radix windows,
      // menus and tooltips size by its --scaling.
      style={{ ["--ui-scale" as string]: uiScale, ["--scaling" as string]: uiScale }}
    >
      <TooltipProvider disabled={dragging || mode.quick || mode.layout || !!mode.capture}>
        {save && (
          <p className="save-notice kit-plate" role="alert">
            {save} Open Settings → Profiles.
          </p>
        )}
        {/* The close-up hides the combat HUD so the character is unobstructed. */}
        {!customizing && !lobby && (
          <>
            <button id="menu-access" className="menu-access" onClick={() => setPanel("menu")}>
              Open game menu
            </button>
            <StealthTint />
            <Nameplates />
            <CombatText />
            <PerformanceDisplay />
            <CombatLogPanel />
            {spectating ? (
              <>
                <SpectatorHud />
                <CombatErrors />
              </>
            ) : (
              <>
                <Frames />
                <UnitMenu />
                <PlayerCastBar />
                <PlayerAuras />
                <ControlAlert />
                <UnitTooltip />
                <StationPrompt />
                <ActionBars />
                <SpellDragPreview />
                <CombatErrors />
                <QuickBinding />
                <LayoutGrid />
                <LayoutToolbar />
              </>
            )}
            {!inHub && (
              <>
                <RoundClock />
                <PreparationCountdown />
                <MatchCountdown />
                <MatchStatus />
              </>
            )}
            {/* The launcher is its own row; the chat keeps its own place. */}
            <Launcher />
            <ChatBox />
          </>
        )}
        <HubCover />
        <ArenaCover />
        <Diagnostics />
        <Scoreboard />
        {/* Above the scoreboard, which lists every death's recap; never
            over the close-up or the launcher page. */}
        {!customizing && !lobby && <DeathRecap />}
        <CustomLobby />
        {/* The queue follows the player from the launcher page into the arena. */}
        <CenterPanel>
          <MatchReady />
          <QueueBar />
          <InvitePrompt />
          <ProgressNotices />
        </CenterPanel>
        <WindowDock />
        <MapEditor />
        <LauncherPage />
        <Customizer />
        <Loading />
        {(mode.panel === "menu" || mode.panel === "settings") && (
          <Modal
            key={mode.panel}
            title={title}
            // Over the arena it is a window like the others; outside it
            // (launcher page, close-up) nothing is behind it to play.
            modal={customizing || lobby}
            className={mode.panel === "menu" ? "menu-dialog" : "settings-dialog"}
            escapeBlocked={!!mode.capture || !!pending}
            close={() => setPanel(null)}
          >
            {mode.panel === "menu" ? <GameMenu /> : <Settings />}
          </Modal>
        )}
        <BindingConflict />
      </TooltipProvider>
    </Theme>
  );
}
