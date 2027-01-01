import {
  BindingResolver,
  chord,
  mouseButtonCode,
  same,
  unsupported,
  wheelCode,
  type Chord,
} from "../domain/bindings/model";
import { config, preferences } from "../state/config";
import { captureMessage, acceptBinding, pendingBinding } from "../state/binding-capture";
import {
  blocksGameplay,
  draggingSpell,
  pressingSpell,
  engine,
  error,
  interaction,
  heldSlots,
  inputReset,
  customizing,
  prematch,
  scoreboardVisible,
  customLobbyVisible,
  setPanel,
} from "../state/session";
import { isEngineReady } from "../domain/abilities/catalog";
import { escapeStopsCast } from "../domain/bindings/escape";
import {
  dispatch,
  input,
  isAiming,
  isAimingWall,
  isCasting,
  stopCasting,
  stopRecentlyRequested,
} from "./commands";
import { installFocusPolicy, isTextEntry, openDropdown } from "./focus";
import { holdTab, stopTabHold } from "./tab-targeting";
import { chatShown, requestChat } from "../state/chat";
import { characterWindowVisible, closeLauncherWindows } from "../state/windows";
import { popupMenu } from "../state/popup-menu";
// Precedence: conflict > capture > quick bind > text entry > Escape stops a cast >
// modal/typing > layout > gameplay (see domain/bindings/escape.ts).
export function installInput(canvas: HTMLCanvasElement, releaseMouse: () => void) {
  const resolver = new BindingResolver();
  const syncHeldSlots = () => {
    heldSlots.set(
      new Set(
        [...resolver.held.values()]
          .filter(({ action }) => action.startsWith("slot:"))
          .map(({ action }) => action.slice(5)),
      ),
    );
  };
  const events = new AbortController(),
    options = { signal: events.signal };
  const cancel = () => {
    stopTabHold();
    resolver.clear();
    syncHeldSlots();
    input.cancel();
    releaseMouse();
  };
  const focusPolicy = installFocusPolicy(canvas, events.signal, cancel);
  const unReset = inputReset.subscribe(cancel);
  let previousEngine = engine.get();
  const unEngine = engine.subscribe(() => {
    const next = engine.get();
    const previous = previousEngine;
    previousEngine = next;
    if (previous && (!next || (!previous.won && next.won) || next.tick < previous.tick)) {
      cancel();
    }
  });
  let previousConfig = config();
  let previousProfile = preferences.get().active;
  // A window or menu opening leaves held keys, the camera and autorun alone;
  // only what blocks gameplay releases them (ADR 0166).
  const modeChanged = () => {
    if (blocksGameplay()) cancel();
    focusPolicy.restore();
  };
  const unsubscribe = interaction.subscribe(modeChanged),
    unconfig = preferences.subscribe(() => {
      const next = config();
      // Settings can change while the player walks: only an edit that moves
      // what the held keys mean releases them.
      const sameControls =
        preferences.get().active === previousProfile &&
        next.bindings === previousConfig.bindings &&
        next.bars === previousConfig.bars &&
        next.assignmentsLocked === previousConfig.assignmentsLocked;
      previousConfig = next;
      previousProfile = preferences.get().active;
      if (!sameControls) cancel();
    });
  // Opening the character close-up releases held movement like a menu does.
  const unCustomize = customizing.subscribe(() => {
    cancel();
    focusPolicy.restore();
  });
  const unPrematch = prematch.subscribe(() => {
    cancel();
    focusPolicy.restore();
  });
  const unScoreboard = scoreboardVisible.subscribe(modeChanged);
  const unCustomLobby = customLobbyVisible.subscribe(modeChanged);
  const unDrag = draggingSpell.subscribe(() => {
    cancel();
    focusPolicy.restore();
  });
  // Binding capture (the bindings editor's or quick binding's): `c` goes
  // to the action being bound, or to the hovered slot.
  // Whether it took the event (false with nothing to bind).
  function captureChord(c: Chord, e: Event & { repeat?: boolean }) {
    const mode = interaction.get();
    const destination =
      mode.capture ?? (mode.hovered ? { action: `slot:${mode.hovered}`, entry: 0 as const } : null);
    if (!destination) return false;
    const problem = unsupported(c);
    if (problem) {
      captureMessage.set(problem);
      return true;
    }
    e.preventDefault();
    if (!e.repeat) acceptBinding(destination.action, destination.entry, c);
    return true;
  }
  // Whether a mouse binding may act on `target` now: as for a key, but never
  // inside a text field or a window (a click there is the window's own).
  function mouseRoutes(target: EventTarget | null) {
    const element = target instanceof Element ? target : null;
    return (
      !draggingSpell.get() &&
      !pressingSpell.get() &&
      !pendingBinding.get() &&
      !blocksGameplay() &&
      !error.get() &&
      focusPolicy.canRoute() &&
      isEngineReady(engine.get()) &&
      !isTextEntry(element) &&
      !element?.closest('[role="dialog"]')
    );
  }
  const capturing = () => {
    const mode = interaction.get();
    return !pendingBinding.get() && (!!mode.capture || mode.quick);
  };
  const mouseChord = (code: string, e: MouseEvent): Chord => ({
    code,
    ctrl: e.ctrlKey,
    alt: e.altKey,
    shift: e.shiftKey,
    meta: e.metaKey,
  });
  const bound = (c: Chord) =>
    Object.values(config().bindings).some((pair) => pair.some((v) => same(v, c)));
  // The middle and side buttons press and release as a key does.
  function mousedown(e: MouseEvent) {
    const code = mouseButtonCode(e.button);
    if (!code) return;
    const c = mouseChord(code, e);
    if (capturing()) {
      if (captureChord(c, e)) e.stopImmediatePropagation();
      return;
    }
    // The menu's own button closes it, as its key does.
    if (interaction.get().panel === "menu" && config().bindings.menu?.some((v) => same(v, c))) {
      e.preventDefault();
      dispatch("menu");
      return;
    }
    if (!mouseRoutes(e.target) || !bound(c)) return;
    // No autoscroll, and no page back or forward on a side button.
    e.preventDefault();
    const action = resolver.down(c, config().bindings);
    if (!action) return;
    syncHeldSlots();
    dispatch(action);
  }
  function mouseup(e: MouseEvent) {
    const code = mouseButtonCode(e.button);
    if (!code) return;
    if (resolver.held.has(code) || bound(mouseChord(code, e))) e.preventDefault();
    resolver.up(code);
    syncHeldSlots();
  }
  // A wheel turn over the game is one press of its binding, in place of the
  // camera's zoom; unbound, it zooms as before. While a wall is aimed it
  // turns the wall (ADR 0232) and presses nothing. One press per notch, at
  // most one every `WHEEL_PRESS_MS` (a touchpad sends many small turns),
  // counted by time: an action that cancels held input (a panel opening)
  // never lets the next turn of the same gesture through early.
  const WHEEL_PRESS_MS = 100;
  const lastWheel = new Map<string, number>();
  const wheelReleases = new Map<string, ReturnType<typeof setTimeout>>();
  function wheel(e: WheelEvent) {
    const code = wheelCode(e);
    if (!code) return;
    const c = mouseChord(code, e);
    if (capturing()) {
      if (captureChord(c, e)) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
      return;
    }
    if (e.target !== canvas || isAimingWall() || !bound(c)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!mouseRoutes(e.target)) return;
    const now = performance.now();
    if (now - (lastWheel.get(code) ?? Number.NEGATIVE_INFINITY) < WHEEL_PRESS_MS) return;
    lastWheel.set(code, now);
    clearTimeout(wheelReleases.get(code));
    resolver.up(code);
    const action = resolver.down(c, config().bindings);
    if (!action) return;
    syncHeldSlots();
    dispatch(action);
    wheelReleases.set(
      code,
      setTimeout(() => {
        wheelReleases.delete(code);
        resolver.up(code);
        syncHeldSlots();
      }, WHEEL_PRESS_MS),
    );
  }
  function keydown(e: KeyboardEvent) {
    // Select-all outside a text field highlights the whole page, and the
    // highlight stays over the game (the user's report of 2026-12-12). A
    // binding on Ctrl+A still reaches the game below.
    if (
      e.code === "KeyA" &&
      (e.ctrlKey || e.metaKey) &&
      !e.altKey &&
      !isTextEntry(document.activeElement)
    )
      e.preventDefault();
    // An open dropdown's Escape is the browser's, which closes the list. No
    // window may see it: one that handles it (Radix) stops the browser too.
    if (e.code === "Escape" && openDropdown(document.activeElement)) {
      e.stopImmediatePropagation();
      return;
    }
    if (draggingSpell.get() || pressingSpell.get()) return;
    const mode = interaction.get();
    // A plain Escape stops the current cast before it closes or opens anything.
    if (
      e.code === "Escape" &&
      !e.shiftKey &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.metaKey &&
      escapeStopsCast({
        capturing: !!pendingBinding.get() || !!mode.capture || mode.quick,
        textEntry: isTextEntry(document.activeElement),
        // Right after a stop, a second Escape goes on to the panels/menu
        // even before the server's snapshot confirms the cast ended. Aiming
        // a ground spell (ADR 0101) ends the same way.
        casting: !error.get() && (isCasting() || isAiming()) && !stopRecentlyRequested(),
      })
    ) {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (!e.repeat) stopCasting();
      return;
    }
    if (pendingBinding.get()) {
      if (e.code === "Escape") {
        pendingBinding.set(null);
        e.preventDefault();
        e.stopImmediatePropagation();
      }
      return;
    }
    if (mode.capture || mode.quick) {
      if (e.code === "Tab" && !mode.capture) return; // Quick binding allows ordinary slot navigation.
      e.stopImmediatePropagation();
      if (e.code === "Escape" && mode.capture?.action !== "menu") {
        e.preventDefault();
        interaction.set({ ...mode, capture: null, quick: false, hovered: null });
        captureMessage.set("Canceled.");
        return;
      }
      captureChord(chord(e), e);
      return;
    }
    // An open menu over the game (which leaves the keys with the game)
    // closes on Escape before the windows or the game menu.
    const menu = popupMenu.get();
    if (e.code === "Escape" && menu && !isTextEntry(document.activeElement)) {
      e.preventDefault();
      // Not the game menu behind it too.
      if (mode.panel) e.stopImmediatePropagation();
      if (!e.repeat) menu();
      return;
    }
    // The game menu and Settings close on Escape, whatever has focus.
    if (
      e.code === "Escape" &&
      (mode.panel === "menu" || mode.panel === "settings") &&
      !isTextEntry(document.activeElement)
    ) {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (!e.repeat) setPanel(null);
      return;
    }
    // The windows drawn over a full-screen page close before it: any over the
    // custom lobby or the scoreboard (ADR 0124), the Character window over
    // the launcher page and the customizer too (ADR 0192).
    if (
      e.code === "Escape" &&
      (customLobbyVisible.get() || scoreboardVisible.get() || characterWindowVisible.get()) &&
      !mode.panel &&
      !isTextEntry(document.activeElement) &&
      closeLauncherWindows()
    ) {
      e.preventDefault();
      return;
    }
    if (
      customLobbyVisible.get() &&
      !scoreboardVisible.get() &&
      e.code === "Escape" &&
      !mode.panel
    ) {
      e.preventDefault();
      customLobbyVisible.set(false);
      return;
    }
    // An open menu inside a window takes its own Escape.
    if (e.code === "Escape" && document.activeElement?.closest('[data-escape-owner="true"]'))
      return;
    // Escape closes the dock's windows (Spells, Friends, Play) first.
    if (e.code === "Escape" && mode.panel === "spellbook" && !isTextEntry(document.activeElement)) {
      e.preventDefault();
      setPanel(null);
      return;
    }
    if (
      e.code === "Escape" &&
      !mode.panel &&
      !customizing.get() &&
      !prematch.get() &&
      !scoreboardVisible.get() &&
      !isTextEntry(document.activeElement) &&
      closeLauncherWindows()
    ) {
      e.preventDefault();
      return;
    }
    if (customizing.get() && e.code === "Escape" && !mode.panel) {
      e.preventDefault();
      customizing.set(false);
      return;
    }
    if (mode.layout && e.code === "Escape") {
      e.preventDefault();
      interaction.set({ ...mode, layout: false });
      return;
    }
    if (
      mode.panel === "menu" &&
      !isTextEntry(document.activeElement) &&
      config().bindings.menu?.some((c) => same(c, chord(e)))
    ) {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (!e.repeat) dispatch("menu");
      return;
    }
    if (blocksGameplay() || error.get() || !focusPolicy.canRoute()) return;
    // Enter opens chat, and `/` opens it with a command started (unless
    // `/` is bound to an action); while typing there, keys go to the chat box.
    const plain = !e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey;
    // `/` by its character (any layout) or the numpad; only when no action
    // is bound to that key.
    const slash =
      (e.key === "/" || e.code === "Slash" || e.code === "NumpadDivide") &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.metaKey &&
      !Object.values(config().bindings).some((pair) => pair.some((c) => same(c, chord(e))));
    if (((e.code === "Enter" || e.code === "NumpadEnter") && plain) || slash) {
      if (chatShown.get()) {
        e.preventDefault();
        e.stopImmediatePropagation();
        // A held key opens the field once, never toggles it.
        if (e.repeat) return;
        cancel();
        requestChat(slash ? "/" : "");
        return;
      }
    }
    // Shift+Tab leaves the game for the page's controls (ADR 0062) unless it
    // is bound (by default to the previous target). It always leaves while
    // the menu key is unbound or the game is loading, so the keyboard is
    // never trapped in the canvas.
    if (
      e.code === "Tab" &&
      e.shiftKey &&
      (!Object.values(config().bindings).some((pair) => pair.some((c) => same(c, chord(e)))) ||
        !config().bindings.menu?.some(Boolean) ||
        !isEngineReady(engine.get()))
    ) {
      cancel();
      focusPolicy.leave();
      e.preventDefault();
      return;
    }
    if (!isEngineReady(engine.get())) return;
    canvas.focus({ preventScroll: true });
    const value = chord(e);
    if (
      e.repeat &&
      Object.values(config().bindings).some((pair) => pair.some((c) => same(c, value)))
    ) {
      e.preventDefault();
      return;
    }
    const action = resolver.down(e, config().bindings);
    if (!action) return;
    e.preventDefault();
    syncHeldSlots();
    dispatch(action);
    // Holding Tab while turning the camera moves the target (tab-targeting.ts).
    if (action === "nextTarget" || action === "previousTarget")
      holdTab(() => resolver.active(action));
  }
  window.addEventListener("keydown", keydown, { ...options, capture: true });
  window.addEventListener("mousedown", mousedown, { ...options, capture: true });
  window.addEventListener("mouseup", mouseup, { ...options, capture: true });
  window.addEventListener("wheel", wheel, { ...options, capture: true, passive: false });
  // A side button's page back or forward comes on its own event in some
  // browsers: never while it is bound.
  window.addEventListener(
    "auxclick",
    (e) => {
      const code = mouseButtonCode(e.button);
      if (code && bound(mouseChord(code, e))) e.preventDefault();
    },
    { ...options, capture: true },
  );
  window.addEventListener(
    "keyup",
    (e) => {
      resolver.up(e.code, e.shiftKey);
      syncHeldSlots();
    },
    options,
  );
  window.addEventListener("blur", cancel, options);
  document.addEventListener(
    "visibilitychange",
    () => {
      if (document.hidden) cancel();
    },
    options,
  );
  return {
    cancel,
    sample() {
      const result = input.readInput();
      result[0] = Number(resolver.active("right")) - Number(resolver.active("left"));
      result[1] =
        input.mouseButtons === 3
          ? -1
          : Number(resolver.active("back")) - Number(resolver.active("forward") || input.autorun);
      if (engine.get()?.spectating && resolver.active("jump")) result[14] = 1;
      return result;
    },
    dispose() {
      events.abort();
      for (const timer of wheelReleases.values()) clearTimeout(timer);
      wheelReleases.clear();
      unsubscribe();
      unconfig();
      unDrag();
      unCustomize();
      unPrematch();
      unScoreboard();
      unCustomLobby();
      unReset();
      unEngine();
      cancel();
    },
  };
}
