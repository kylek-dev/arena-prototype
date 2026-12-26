import { clearInventory, loadInventory } from "../state/inventory";
import { adaptSnapshot, needsImmediateDelivery } from "../bridge/snapshot";
import { loadEngine } from "../bridge/loader";
import { readGraphics } from "../state/graphics";
import { sheathed } from "../state/sheath";
import { readLighting } from "../state/lighting";
import { loadStartupMap, onMapStatus, readMap } from "../state/map-editor";
import { onAdmin, readAdmin } from "../state/proving";
import {
  beforeMatch,
  customizerVisible,
  enterArena,
  onAppearances,
  readAppearance,
  readPreview,
  remoteAppearances,
} from "../state/appearance";
import { observeCastResult, observeSwingFacing } from "./cast-feedback";
import { observeCastEnds } from "./cast-endings";
import { clearCombatLog, observeCombatLog } from "./combat-log";
import {
  customLobbyVisible,
  engine,
  error,
  focus,
  interaction,
  nameplateScene,
} from "../state/session";
import { reconcileFocus } from "../domain/units/selection";
import { focusableUnits } from "../domain/units/tags";
import { installPointer } from "./pointer";
import { interactStation, installStations } from "./stations";
import { installWorldCursor } from "./world-cursor";
import { installUnitHover } from "./unit-hover";
import { input, interactUnit } from "./commands";
import { classById } from "../domain/classes";
import { classChoice } from "../state/class-choice";
import { buildOf, statBuilds } from "../state/stat-builds";
import { installPerClassBars } from "./class-bars";
import { installInput } from "./input-router";
import { installSpellDragging } from "./spell-drag";
import {
  debugEnabled,
  measureFrames,
  metrics,
  recordError,
  recordStartup,
  recordState,
} from "./diagnostics";
import { browserLink, installJoinLinks, takeJoinFragment } from "./network";
import { browserQueue, installPartyLinks } from "./matchmaking";
import { browserAccount } from "./account";
import { browserPreferenceSync } from "./browser-preference-sync";
import { accountService, friendsService } from "../state/account";
import { browserFriends } from "./friends";
import { browserSocial, followAccount } from "./social";
import { installSystemEvents } from "./system-events";
import { installTelemetry } from "./telemetry";
import { installAmbience } from "./ambience";
import { installAudio } from "./audio";
import { installUiSounds } from "./ui-sounds";
import { installUiSoundControls } from "./ui-sound-controls";
import { installUiSoundEvents } from "./ui-sound-events";
import {
  matchQueue,
  networkLink,
  remoteCosmetics,
  remoteHandles,
  remoteTags,
} from "../state/network";
import { arenaWanted } from "../domain/arena";
import { parseCosmetics, withCosmetics } from "../domain/cosmetics";
import { parseHandles, parseTags, withHandles, withTags } from "../domain/handles";
import { clearPostMatchScoreboard, syncPostMatchScoreboard } from "../state/scoreboard";
export function startRuntime(canvas: HTMLCanvasElement) {
  const pointer = installPointer(canvas, () => router.cancel());
  const router = installInput(canvas, pointer.end);
  const stopSpellDrop = installSpellDragging(canvas);
  const unitHover = installUnitHover(canvas);
  const stopStations = installStations();
  const stopWorldCursor = installWorldCursor(canvas);
  const sound = installAudio();
  const uiSounds = installUiSounds(sound.open);
  const ambience = installAmbience(sound.open);
  const stopUiSoundControls = installUiSoundControls();
  const telemetry = installTelemetry(canvas);
  const fail = (message: string, cause?: unknown) => {
    // Every failure is reported, even after the first one is shown.
    telemetry.failure(cause, message);
    if (error.get()) return;
    recordError(message);
    error.set(`${message} Update your browser or try another one.`);
    router.cancel();
  };
  window.addEventListener("error", (e) => fail(e.message));
  window.addEventListener("unhandledrejection", (e) => fail(String(e.reason?.message ?? e.reason)));
  const link = browserLink();
  networkLink.set(link);
  // Practice plays the chosen class (ADR 0128): the engine restarts the
  // round when it changes.
  const practiceClass = () => input.setPracticeClass(classById(classChoice.get())?.index ?? null);
  practiceClass();
  const stopPracticeClass = classChoice.subscribe(practiceClass);
  // And its stat points (ADR 0168), live.
  const practiceStats = () => input.setPracticeStats(buildOf(classChoice.get()));
  practiceStats();
  const stopPracticeStats = [classChoice, statBuilds].map((store) =>
    store.subscribe(practiceStats),
  );
  // Each class keeps its own action bars (ADR 0128).
  const stopClassBars = installPerClassBars(engine);
  // A seat found by the queue is joined like any other, leaving the home
  // screen if the player is still there.
  const queue = browserQueue(
    (ticket) => {
      clearPostMatchScoreboard();
      // A new match or world: the last one's log and recaps go (ADR 0123).
      clearCombatLog();
      customLobbyVisible.set(false);
      interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
      if (beforeMatch.get() || customizerVisible.get()) enterArena(() => {});
      // A hub world (ADR 0057) is joined like a match.
      if (!ticket.world) queue.system("Joining the match.");
      link.join(ticket);
    },
    // The door took the page out of its world: close that connection.
    () => {
      if (link.state.get().world) link.leave();
    },
    // A new display name, title or glow shows in the world at once.
    (ticket) => link.restyle(ticket),
  );
  matchQueue.set(queue);
  // Who is logged in, if this door offers login (ADR 0055).
  const { account, stop: stopAccount } = browserAccount();
  accountService.set(account);
  const friends = browserFriends();
  friendsService.set(friends);
  const stopSocial = followAccount(account, queue, friends, browserSocial());
  // The weapon glows the account wears show on its fighter (ADR 0150):
  // read the inventory on logging in, forget it on logging out.
  let inventoryOf: string | null = null;
  const followInventory = () => {
    const who = account.state.get().me?.account ?? null;
    if (who === inventoryOf) return;
    inventoryOf = who;
    if (who === null) clearInventory();
    else void loadInventory();
  };
  const stopInventory = account.state.subscribe(followInventory);
  // The settings profiles follow the account (ADR 0205).
  const stopPreferenceSync = browserPreferenceSync(account);
  followInventory();
  const stopSystem = installSystemEvents(queue, friends, engine, link.state);
  const stopUiSoundEvents = installUiSoundEvents(queue);
  void account.refresh();
  const stopPartyLinks = installPartyLinks(queue);
  // A join link wins; otherwise a reload rejoins this tab's match.
  const joining = takeJoinFragment() ?? link.resumable();
  // The launcher page comes first, unless a join link or a reloaded match
  // is already taking the player into one; a join that ends before it ever
  // opens (the match is over) shows the page after all.
  let stopJoinWatch = () => {};
  if (joining) {
    stopJoinWatch = link.state.subscribe(() => {
      const phase = link.state.get().phase;
      if (phase === "open") stopJoinWatch();
      else if (phase === "ended") {
        stopJoinWatch();
        beforeMatch.set(true);
      }
    });
    link.join(joining);
  } else beforeMatch.set(true);
  const stopJoinLinks = installJoinLinks(link);
  let lastDelivery = 0;
  window.arenaShell = {
    readNetwork: link.read,
    sendNetwork: link.send,
    onNetwork: link.onStatus,
    onAppearances,
    onHandles: (raw) => remoteHandles.set(parseHandles(raw)),
    onTags: (raw) => remoteTags.set(parseTags(raw)),
    onCosmetics: (raw) => remoteCosmetics.set(parseCosmetics(raw)),
    readInput: router.sample,
    readHover: unitHover.read,
    readGraphics,
    readSheathed: sheathed.get,
    readLighting,
    readMap,
    wantsArena: () =>
      arenaWanted({
        hub: queue.hub.get().status,
        link: link.state.get(),
        prematch: beforeMatch.get(),
        customizing: customizerVisible.get(),
      }),
    readAdmin,
    onAdmin,
    readAppearance,
    readPreview,
    onMapStatus,
    onAudioSetup: sound.onAudioSetup,
    onAudio: sound.onAudio,
    onAmbienceSetup: ambience.onSetup,
    onAmbience: ambience.onCommands,
    // A right-click on a unit's body interacts with it (ADR 0146).
    onInteractUnit: (tag) => interactUnit(tag, "interact"),
    // A right click on the mirror or the forge (ADR 0193).
    onInteractStation: interactStation,
    onState(raw) {
      try {
        // Fighters are named by their relayed handles in a network match,
        // and shown by their display names and titles (ADR 0151).
        const next = withCosmetics(
            withTags(withHandles(adaptSnapshot(raw), remoteHandles.get()), remoteTags.get()),
            remoteCosmetics.get(),
          ),
          previous = engine.get();
        recordState(next.frames);
        recordStartup(next.startup);
        observeCastResult(next);
        observeSwingFacing(next);
        observeCastEnds(next);
        observeCombatLog(next);
        nameplateScene.set(next);
        const currentFocus = focus.get();
        if (currentFocus !== null) {
          focus.set(
            reconcileFocus(
              currentFocus,
              focusableUnits(next),
              !!previous && (next.tick < previous.tick || next.teamSize !== previous.teamSize),
            ),
          );
        }
        // Deliver cooldown edges immediately so starting/finishing never waits
        // for the ordinary HUD throttle. In-between snapshots animate in rAF.
        const now = performance.now();
        if (now - lastDelivery < 80 && !needsImmediateDelivery(previous, next)) return;
        lastDelivery = now;
        engine.set(next);
        syncPostMatchScoreboard(next, link.state.get());
        if (!previous && document.activeElement === document.body) canvas.focus();
      } catch (e) {
        fail(String(e), e);
      }
    },
  };
  if (debugEnabled)
    window.arenaDebug = {
      get state() {
        return structuredClone(engine.get());
      },
      get metrics() {
        return metrics();
      },
    };
  const stopFrameTiming = measureFrames(() => (engine.get()?.frames ?? 0) > 30);
  // The arena starts from the map embedded at build time; the file (which the
  // editor may have saved since, or the map last opened on this device)
  // replaces it as soon as it arrives.
  void loadStartupMap();
  loadEngine().catch((e) => {
    console.error(e);
    fail(String(e.message ?? e), e);
  });
  return () => {
    stopPracticeClass();
    for (const stop of stopPracticeStats) stop();
    stopUiSoundControls();
    stopUiSoundEvents();
    uiSounds.dispose();
    ambience.dispose();
    sound.dispose();
    stopClassBars();
    stopJoinWatch();
    telemetry.stop();
    stopJoinLinks();
    stopPartyLinks();
    queue.dispose();
    matchQueue.set(null);
    stopSystem();
    stopSocial();
    stopInventory();
    stopPreferenceSync();
    stopAccount();
    accountService.set(null);
    friendsService.set(null);
    link.dispose();
    networkLink.set(null);
    remoteAppearances.set(null);
    remoteHandles.set(null);
    remoteTags.set(null);
    remoteCosmetics.set(null);
    clearPostMatchScoreboard();
    clearCombatLog();
    customLobbyVisible.set(false);
    stopFrameTiming();
    router.dispose();
    pointer.dispose();
    stopSpellDrop();
    unitHover.dispose();
    stopWorldCursor();
    stopStations();
    nameplateScene.set(null);
  };
}
