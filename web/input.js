// Deterministic browser intent state. No DOM, renderer, clocks, or game authority.
import { SPELLS } from './src/generated/spells.js';

const keys = new Set(['KeyW', 'KeyA', 'KeyS', 'KeyD', 'Digit1', 'Tab', 'Escape', 'KeyR', 'Space', 'NumLock']);

// Cast codes are spell indices from 1 (0 is no cast): the order of the spell
// table generated from the combat data (src/generated/spells.js, ADR 0093),
// which the engine embeds too.
const CAST_CODES = Object.fromEntries(SPELLS.map((spell) => [spell.id, spell.index + 1]));

export class InputState {
  constructor() {
    this.held = new Set();
    this.pointerWasLocked = false;
    this.castBufferMs = 0;
    this.groundAtCursor = false;
    this.practiceClass = 0;
    this.practiceStats = null;
    this.lastWheel = { at: -Infinity, fine: false, counted: -Infinity };
    this.cancel();
  }

  get dragging() { return this.mouseButtons !== 0; }
  get looking() { return this.dragging && (this.gesture.distance >= 4 || this.gesture.usedChord); }

  keyDown(event, focused = true) {
    if (!focused || !keys.has(event.code) || event.ctrlKey || event.metaKey || event.altKey) return 'ignore';
    if (event.code === 'Tab' && event.shiftKey) return 'leave';
    this.held.add(event.code);
    if (!event.repeat) {
      if (event.code === 'Digit1') this.attack = true;
      if (event.code === 'Tab') this.select = true;
      if (event.code === 'Escape') this.clear = true;
      if (event.code === 'KeyR') this.reset = true;
      if (event.code === 'Space') this.jump = true;
      if (event.code === 'NumLock') this.autorun = !this.autorun;
      if (event.code === 'KeyW' || event.code === 'KeyS') this.autorun = false;
    }
    return 'game';
  }

  keyUp(code) { this.held.delete(code); }
  /** The attack input (ABI field 2, ADR 0125): the engine resolves it by
   * class, engaging a weapon or casting the basic spell. */
  requestAttack() { this.attack = true; }
  /** Casts `spell` (ABI field 19). With `targetActor`, an engine actor
   * index, the cast goes at that unit instead of the selection, which does
   * not change (ABI field 26, rites); -1 sends none. An invalid
   * `targetActor` is ignored and the cast aims as usual. */
  requestCast(spell, targetActor) {
    const code = CAST_CODES[spell] ?? 0;
    if (!code) return;
    this.castSpell = code;
    this.castTarget = Number.isInteger(targetActor) && targetActor >= 0 ? targetActor : -1;
  }
  /** The cast buffer setting in ms, sent every frame (ABI field 22, ADR 0058). */
  setCastBuffer(ms) {
    this.castBufferMs = Number.isFinite(ms) && ms >= 0 ? ms : 0;
  }
  /** Whether ground spells cast at the cursor at once instead of aiming
   * (ABI field 23, ADR 0101), sent every frame. */
  setGroundAtCursor(on) {
    this.groundAtCursor = on === true;
  }
  /** The chosen class's wire index (ABI field 24, ADR 0128), sent every
   * frame as the index plus one (0: none): practice plays it, restarting
   * the round when it changes. */
  setPracticeClass(index) {
    this.practiceClass = Number.isInteger(index) && index >= 0 && index < 255 ? index + 1 : 0;
  }
  /** The chosen class's stat points (ABI fields 27-30, ADR 0168: cast speed,
   * critical strikes, defense, Ruin), sent every frame (-1 each: none): practice
   * plays them at once. */
  setPracticeStats(build) {
    const points = build ? [build.castSpeed, build.crit, build.defense, build.ruin] : [];
    this.practiceStats = points.length === 4 && points.every((n) => Number.isInteger(n) && n >= 0 && n <= 255) ? points : null;
  }
  /** Cancels the local player's own buffs of `spell` on the next tick (ABI
   * field 25, ADR 0146): a right-click on one of its buffs. The rules end
   * only what the player may cancel. */
  requestCancelAura(spell) {
    const code = CAST_CODES[spell] ?? 0;
    if (code) this.cancelAura = code;
  }
  /** Cancels the local player's active cast, or ends ground aiming first,
   * on the next tick (ABI field 21). */
  requestStopCast() { this.stopCast = true; }
  requestReset() { this.cancel(); this.reset = true; }
  requestSpectatorCamera(target) {
    if (target === 'free') {
      this.spectatorCmd = -1;
    } else if (Number.isInteger(target) && target >= 0 && target < 6) {
      this.spectatorCmd = target;
    }
  }
  /** A wheel event: zoom, and the notches it turned (ABI field 31, up
   * positive), which turn an aimed wall (ADR 0232). A mouse sends one event
   * a notch. A touchpad sends many small ones, so a run of those counts as a
   * notch at most every 100 ms. */
  wheel(deltaY, deltaX = 0, at = 0) {
    this.zoom += deltaY;
    // Shift turns the wheel sideways in some browsers.
    const delta = deltaY || deltaX;
    if (!delta) return;
    const last = this.lastWheel;
    const fine = Math.abs(delta) < 40 || (last.fine && at - last.at < 100);
    const counts = !fine || at - last.counted >= 100;
    if (counts) this.wheelNotches -= Math.sign(delta);
    this.lastWheel = { at, fine, counted: counts ? at : last.counted };
  }

  mouseDown({ button, buttons, x, y }) {
    if (button !== 0 && button !== 2) return false;
    if (!this.dragging) this.gesture = { x, y, distance: 0, usedChord: false, startedLeft: button === 0 };
    this.mouseButtons = buttons & 3;
    // Both-button walking takes over from autorun; single buttons only look or turn.
    if (this.mouseButtons === 3) this.autorun = false;
    if (this.mouseButtons === 3 && this.gesture) this.gesture.usedChord = true;
    if (this.looking && (this.mouseButtons & 2)) this.steerPending = true;
    return true;
  }

  mouseMove({ buttons, movementX, movementY }) {
    // Ignore pointer-lock recentering and unrelated mouse movement.
    if (!this.dragging || !this.gesture || !(buttons & this.mouseButtons)) return;
    this.gesture.distance += Math.hypot(movementX, movementY);
    if (this.gesture.distance < 4) return;
    this.orbitX += movementX;
    this.orbitY += movementY;
    if (this.mouseButtons & 2) this.steerPending = true;
    else this.freeLookPending = true;
  }

  mouseUp({ button, buttons }) {
    if (!this.dragging || (button !== 0 && button !== 2)) return false;
    this.mouseButtons = buttons & 3;
    if (this.dragging) return true;
    if (button === 0 && this.gesture?.startedLeft && !this.gesture.usedChord && this.gesture.distance < 4) {
      this.click = [this.gesture.x, this.gesture.y];
    }
    if (button === 2 && this.gesture && !this.gesture.startedLeft && !this.gesture.usedChord && this.gesture.distance < 4) {
      this.focusClick = [this.gesture.x, this.gesture.y];
    }
    this.gesture = null;
    return true;
  }

  // Return whether the adapter should exit a late pointer-lock grant.
  pointerLockChanged(locked) {
    const exitLock = locked && !this.dragging;
    if (!locked && this.pointerWasLocked && this.dragging) this.cancel();
    this.pointerWasLocked = locked;
    return exitLock;
  }

  cancel() {
    this.held.clear();
    this.mouseButtons = 0;
    this.gesture = null;
    this.attack = this.select = this.clear = this.reset = false;
    this.selectPlayer = false;
    this.jump = false;
    this.autorun = false;
    this.orbitX = this.orbitY = this.zoom = this.wheelNotches = 0;
    this.steerPending = this.freeLookPending = false;
    this.click = null;
    this.focusClick = null;
    this.selectActor = -1;
    this.teamSize = 0;
    this.castSpell = 0;
    this.castTarget = -1;
    this.spectatorCmd = -2;
    this.stopCast = false;
    this.cancelAura = 0;
  }

  readInput() {
    // Positional ABI consumed by arena-client's platform bridge. Held input
    // persists; edge-triggered actions and accumulated deltas drain once.
    const input = [Number(this.held.has('KeyD')) - Number(this.held.has('KeyA')), this.mouseButtons === 3 ? -1 : Number(this.held.has('KeyS')) - Number(this.held.has('KeyW') || this.autorun), Number(this.attack), Number(this.select), Number(this.clear), Number(this.reset), this.orbitX, this.orbitY, this.zoom, this.click?.[0] ?? -1, this.click?.[1] ?? -1, Number((this.looking && Boolean(this.mouseButtons & 2)) || this.steerPending), Number((this.looking && this.mouseButtons === 1) || this.freeLookPending)];
    input.push(Number(this.selectPlayer));
    input.push(Number(this.jump));
    input.push(this.focusClick?.[0] ?? -1, this.focusClick?.[1] ?? -1);
    input.push(this.selectActor, this.teamSize);
    input.push(this.castSpell);
    input.push(this.spectatorCmd);
    input.push(Number(this.stopCast));
    input.push(this.castBufferMs ?? 0);
    input.push(Number(this.groundAtCursor === true));
    input.push(this.practiceClass ?? 0);
    input.push(this.cancelAura ?? 0);
    this.cancelAura = 0;
    input.push(this.castSpell ? (this.castTarget ?? -1) : -1);
    input.push(...(this.practiceStats ?? [-1, -1, -1, -1]));
    input.push(this.wheelNotches);
    this.castTarget = -1;
    this.stopCast = false;
    this.spectatorCmd = -2;
    this.castSpell = 0;
    this.selectActor = -1;
    this.teamSize = 0;
    this.focusClick = null;
    this.jump = false;
    this.selectPlayer = false;
    this.attack = this.select = this.clear = this.reset = false;
    this.orbitX = this.orbitY = this.zoom = this.wheelNotches = 0;
    this.click = null;
    this.steerPending = this.freeLookPending = false;
    return input;
  }
}
