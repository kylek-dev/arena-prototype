import test from 'node:test';
import assert from 'node:assert/strict';
import { InputState } from '../../web/input.js';
import { SPELLS } from '../../web/src/generated/spells.js';

const sample = (input) => {
  const [x, z, attack, select, clear, reset, orbitX, orbitY, zoom, clickX, clickY, steer, freeLook] = input.readInput();
  return { x, z, attack, select, clear, reset, orbitX, orbitY, zoom, clickX, clickY, steer, freeLook };
};
const down = (input, button, buttons) => input.mouseDown({ button, buttons, x: 25, y: 40 });
const move = (input, buttons, movementX = 12, movementY = 5) => input.mouseMove({ buttons, movementX, movementY });

const idle = sample(new InputState());

test('Space appends a one-shot jump without changing existing ABI fields', () => {
  const input = new InputState();
  const before = input.readInput();
  input.keyDown({ code: 'Space' });
  const jumped = input.readInput();
  assert.deepEqual(jumped.slice(0, 14), before.slice(0, 14));
  assert.equal(jumped[14], 1);
  assert.equal(input.readInput()[14], 0);
  input.keyDown({ code: 'Space', repeat: true });
  assert.equal(input.readInput()[14], 0);
  input.keyUp('Space');
  input.keyDown({ code: 'Space' });
  assert.equal(input.readInput()[14], 1);
  input.keyDown({ code: 'Space' });
  input.cancel();
  assert.equal(input.readInput()[14], 0);
});

test('NumLock toggles autorun forward; W/S, a second press, or cancel stop it', () => {
  const input = new InputState();
  input.keyDown({ code: 'NumLock' });
  assert.equal(sample(input).z, -1);
  assert.equal(sample(input).z, -1);
  input.keyDown({ code: 'NumLock', repeat: true });
  assert.equal(sample(input).z, -1);
  input.keyDown({ code: 'NumLock' });
  assert.equal(sample(input).z, 0);
  input.keyDown({ code: 'NumLock' });
  input.keyDown({ code: 'KeyS' });
  input.keyUp('KeyS');
  assert.equal(sample(input).z, 0);
  input.keyDown({ code: 'NumLock' });
  input.cancel();
  assert.deepEqual(sample(input), idle);
});

test('both-button walking stops autorun; single-button clicks and drags keep it', () => {
  const input = new InputState();
  input.keyDown({ code: 'NumLock' });
  for (const [button, buttons] of [[0, 1], [2, 2]]) {
    down(input, button, buttons);
    move(input, buttons);
    assert.equal(sample(input).z, -1);
    input.mouseUp({ button, buttons: 0 });
    assert.equal(sample(input).z, -1);
  }
  down(input, 0, 1);
  input.mouseUp({ button: 0, buttons: 0 });
  assert.equal(sample(input).z, -1);
  down(input, 2, 2);
  down(input, 0, 3);
  assert.equal(sample(input).z, -1);
  input.mouseUp({ button: 0, buttons: 2 });
  input.mouseUp({ button: 2, buttons: 0 });
  assert.equal(sample(input).z, 0);
});

test('keyboard movement persists between samples and opposing keys cancel', () => {
  const input = new InputState();
  input.keyDown({ code: 'KeyW' });
  input.keyDown({ code: 'KeyD' });
  assert.equal(sample(input).z, -1);
  assert.equal(sample(input).x, 1);
  input.keyDown({ code: 'KeyS' });
  input.keyDown({ code: 'KeyA' });
  assert.deepEqual(sample(input), idle);
  input.keyUp('KeyD');
  input.keyUp('KeyW');
  assert.equal(sample(input).x, -1);
  assert.equal(sample(input).z, 1);
});

for (const [code, action] of [['Digit1', 'attack'], ['Tab', 'select'], ['Escape', 'clear'], ['KeyR', 'reset']]) {
  test(`${code} emits ${action} once, ignores repeats, and rearms on a new press`, () => {
    const input = new InputState();
    input.keyDown({ code });
    assert.equal(sample(input)[action], 1);
    assert.equal(sample(input)[action], 0);
    input.keyDown({ code, repeat: true });
    assert.equal(sample(input)[action], 0);
    input.keyUp(code);
    input.keyDown({ code });
    assert.equal(sample(input)[action], 1);
  });
}

test('unfocused input, unrelated keys, and browser shortcuts leave intent unchanged', () => {
  const input = new InputState();
  assert.equal(input.keyDown({ code: 'KeyW' }, false), 'ignore');
  assert.equal(input.keyDown({ code: 'F5' }), 'ignore');
  for (const modifier of ['ctrlKey', 'metaKey', 'altKey']) {
    assert.equal(input.keyDown({ code: 'KeyR', [modifier]: true }), 'ignore');
  }
  assert.equal(input.keyDown({ code: 'Tab', shiftKey: true }), 'leave');
  assert.deepEqual(sample(input), idle);
});

test('left drag accumulates free look without mouse-driven walking or steering', () => {
  const input = new InputState();
  down(input, 0, 1);
  move(input, 1);
  move(input, 1, 3, -2);
  assert.deepEqual(sample(input), { ...idle, orbitX: 15, orbitY: 3, freeLook: 1 });
  assert.deepEqual(sample(input), { ...idle, freeLook: 1 });
  input.mouseUp({ button: 0, buttons: 0 });
  assert.deepEqual(sample(input), idle);
});

test('right drag steers without walking and retains held keyboard movement on release', () => {
  const input = new InputState();
  down(input, 2, 2);
  move(input, 2);
  assert.deepEqual(sample(input), { ...idle, orbitX: 12, orbitY: 5, steer: 1 });
  input.keyDown({ code: 'KeyW' });
  input.mouseUp({ button: 2, buttons: 0 });
  assert.deepEqual(sample(input), { ...idle, z: -1 });
});

for (const [first, second] of [[0, 2], [2, 0]]) {
  test(`buttons ${first} then ${second} walk and steer; partial release retains only the remaining mode`, () => {
    const input = new InputState();
    down(input, first, first === 0 ? 1 : 2);
    down(input, second, 3);
    move(input, 3);
    assert.deepEqual(sample(input), { ...idle, z: -1, orbitX: 12, orbitY: 5, steer: 1 });
    assert.deepEqual(sample(input), { ...idle, z: -1, steer: 1 });
    const remaining = second === 0 ? 1 : 2;
    input.mouseUp({ button: first, buttons: remaining });
    assert.equal(input.dragging, true);
    const mode = second === 0 ? 'freeLook' : 'steer';
    assert.deepEqual(sample(input), { ...idle, [mode]: 1 });
    move(input, remaining);
    assert.deepEqual(sample(input), { ...idle, orbitX: 12, orbitY: 5, [mode]: 1 });
    input.mouseUp({ button: second, buttons: 0 });
    assert.equal(input.dragging, false);
    assert.deepEqual(sample(input), idle); // A chord must never select a target.
  });
}

test('both-button walking overrides backward keyboard input until partial release', () => {
  const input = new InputState();
  input.keyDown({ code: 'KeyS' });
  down(input, 0, 1);
  down(input, 2, 3);
  assert.equal(sample(input).z, -1);
  input.mouseUp({ button: 0, buttons: 2 });
  assert.equal(sample(input).z, 1);
});

test('an ordinary left click emits canvas-relative coordinates once', () => {
  const input = new InputState();
  down(input, 0, 1);
  move(input, 1, 2, 0);
  input.mouseUp({ button: 0, buttons: 0 });
  assert.deepEqual(sample(input), { ...idle, clickX: 25, clickY: 40 });
  assert.deepEqual(sample(input), idle);
});

test('a right click appends one-shot focus coordinates without targeting, turning or attacking', () => {
  const input = new InputState();
  const before = input.readInput();
  down(input, 2, 2);
  move(input, 2, 2, 0);
  input.mouseUp({ button: 2, buttons: 0 });
  const focused = input.readInput();
  assert.deepEqual(focused.slice(0, 15), before.slice(0, 15));
  assert.deepEqual(focused.slice(15, 17), [25, 40]);
  assert.deepEqual(input.readInput().slice(15, 17), [-1, -1]);
  down(input, 2, 2);
  input.mouseUp({ button: 2, buttons: 0 });
  input.cancel();
  assert.deepEqual(input.readInput().slice(15, 17), [-1, -1]);
});

test('right drags, reversed motion, and either two-button chord never focus', () => {
  for (const distance of [4, 5]) {
    const input = new InputState();
    down(input, 2, 2);
    move(input, 2, distance, 0);
    move(input, 2, -distance, 0);
    input.mouseUp({ button: 2, buttons: 0 });
    assert.deepEqual(input.readInput().slice(15, 17), [-1, -1]);
  }
  for (const [first, second] of [[0, 2], [2, 0]]) {
    const input = new InputState();
    down(input, first, first === 0 ? 1 : 2);
    down(input, second, 3);
    input.mouseUp({ button: first, buttons: second === 0 ? 1 : 2 });
    input.mouseUp({ button: second, buttons: 0 });
    assert.deepEqual(input.readInput().slice(15, 17), [-1, -1]);
  }
});

for (const distance of [4, 5]) {
  test(`movement of ${distance}px is a drag and cannot become a target click`, () => {
    const input = new InputState();
    down(input, 0, 1);
    move(input, 1, distance, 0);
    input.mouseUp({ button: 0, buttons: 0 });
    assert.deepEqual(sample(input), { ...idle, orbitX: distance, freeLook: 1 });
    assert.deepEqual(sample(input), idle);
  });
}

test('drag threshold uses cumulative path length even when motion reverses', () => {
  const input = new InputState();
  down(input, 0, 1);
  move(input, 1, 2, 0);
  move(input, 1, -2, 0);
  input.mouseUp({ button: 0, buttons: 0 });
  assert.equal(sample(input).clickX, -1);
});

test('right clicks, middle buttons, and idle releases cannot select a target', () => {
  const input = new InputState();
  assert.equal(down(input, 1, 4), false);
  assert.equal(input.dragging, false);
  assert.equal(input.mouseUp({ button: 0, buttons: 0 }), false);
  down(input, 2, 2);
  input.mouseUp({ button: 1, buttons: 2 });
  assert.equal(input.dragging, true);
  input.mouseUp({ button: 2, buttons: 0 });
  assert.deepEqual(sample(input), idle);
});

test('zero-button recentering and unrelated motion do not change look intent', () => {
  const input = new InputState();
  move(input, 1);
  down(input, 0, 1);
  move(input, 0, 2000, 2000);
  move(input, 2, 2000, 2000);
  assert.deepEqual(sample(input), idle);
});

test('a short drag drained after release retains its last steering intent for one sample', () => {
  const input = new InputState();
  down(input, 2, 2);
  move(input, 2);
  input.mouseUp({ button: 2, buttons: 0 });
  assert.deepEqual(sample(input), { ...idle, orbitX: 12, orbitY: 5, steer: 1 });
  assert.deepEqual(sample(input), idle);
});

function dirtyInput() {
  const input = new InputState();
  input.keyDown({ code: 'KeyW' });
  input.keyDown({ code: 'Tab' });
  input.keyDown({ code: 'Escape' });
  input.keyDown({ code: 'KeyR' });
  input.requestAttack();
  input.wheel(50);
  down(input, 0, 1);
  input.mouseUp({ button: 0, buttons: 0 }); // Queued click.
  down(input, 2, 2);
  down(input, 0, 3);
  move(input, 3);
  return input;
}

test('focus/visibility cancellation clears held keys, capture, queued actions, clicks and deltas', () => {
  const input = dirtyInput();
  input.cancel();
  assert.equal(input.dragging, false);
  assert.deepEqual(sample(input), idle);
  input.mouseUp({ button: 0, buttons: 0 });
  assert.deepEqual(sample(input), idle);
});

test('pointer-lock loss cancels all input; duplicate unlocked notifications do not cancel fresh input', () => {
  const input = dirtyInput();
  assert.equal(input.pointerLockChanged(true), false);
  assert.equal(input.pointerLockChanged(false), false);
  assert.deepEqual(sample(input), idle);
  input.keyDown({ code: 'KeyW' });
  input.pointerLockChanged(false);
  assert.equal(sample(input).z, -1);
});

test('a late async pointer-lock grant requests exit without resurrecting mouse input', () => {
  const input = new InputState();
  down(input, 2, 2);
  input.mouseUp({ button: 2, buttons: 0 });
  sample(input);
  assert.equal(input.pointerLockChanged(true), true);
  input.pointerLockChanged(false);
  assert.deepEqual(sample(input), idle);
});

test('lock denial retains drag fallback and keyboard input', () => {
  const input = new InputState();
  input.keyDown({ code: 'KeyW' });
  down(input, 2, 2);
  input.pointerLockChanged(false);
  move(input, 2);
  assert.deepEqual(sample(input), { ...idle, z: -1, orbitX: 12, orbitY: 5, steer: 1 });
});

test('HUD reset discards pending input and emits reset once', () => {
  const input = dirtyInput();
  input.requestReset();
  assert.deepEqual(sample(input), { ...idle, reset: 1 });
  assert.deepEqual(sample(input), idle);
  input.requestAttack();
  assert.equal(sample(input).attack, 1);
  assert.deepEqual(sample(input), idle);
});

test('the Rust bridge input array keeps its positional contract and drains deltas', () => {
  const input = new InputState();
  input.keyDown({ code: 'KeyW' });
  input.keyDown({ code: 'Tab' });
  input.requestAttack();
  input.wheel(150);
  input.wheel(-30);
  down(input, 2, 2);
  move(input, 2, 10, 5);
  // The attack input is field 2 alone: the engine resolves it by class
  // (ADR 0125), so no cast code rides with it.
  assert.deepEqual(input.readInput(), [0, -1, 1, 1, 0, 0, 10, 5, 120, -1, -1, 1, 0, 0, 0, -1, -1, -1, 0, 0, -2, 0, 0, 0, 0, 0, -1, -1, -1, -1, -1, -1]);
  assert.deepEqual(input.readInput(), [0, -1, 0, 0, 0, 0, 0, 0, 0, -1, -1, 1, 0, 0, 0, -1, -1, -1, 0, 0, -2, 0, 0, 0, 0, 0, -1, -1, -1, -1, -1, 0]);
});

test('requestCancelAura sends the buff\'s cast code in field 25 once, and cancel clears it (ADR 0146)', () => {
  const input = new InputState();
  const renew = SPELLS.find((spell) => spell.id === 'test_renew');
  assert.equal(input.readInput()[25], 0);
  input.requestCancelAura('test_renew');
  assert.equal(input.readInput()[25], renew.index + 1);
  assert.equal(input.readInput()[25], 0);
  input.requestCancelAura('no_such_spell');
  assert.equal(input.readInput()[25], 0);
  input.requestCancelAura('test_renew');
  input.cancel();
  assert.equal(input.readInput()[25], 0);
});

test('requestSpectatorCamera encodes free and follow actor commands at index 20 and drains once', () => {
  const input = new InputState();
  assert.equal(input.readInput()[20], -2);
  input.requestSpectatorCamera(3);
  assert.equal(input.readInput()[20], 3);
  assert.equal(input.readInput()[20], -2);
  input.requestSpectatorCamera('free');
  assert.equal(input.readInput()[20], -1);
  assert.equal(input.readInput()[20], -2);
  input.requestSpectatorCamera(99);
  assert.equal(input.readInput()[20], -2);
  input.requestSpectatorCamera(1);
  input.cancel();
  assert.equal(input.readInput()[20], -2);
});

test('requestCast encodes each spell of the table in the appended bridge field and drains once', () => {
  const input = new InputState();
  assert.ok(SPELLS.length > 0);
  for (const spell of SPELLS) {
    input.requestCast(spell.id);
    const frame = input.readInput();
    assert.equal(frame[19], spell.index + 1, spell.id);
    // A cast is never the attack input, Pulse included (ADR 0125).
    assert.equal(frame[2], 0);
    assert.equal(input.readInput()[19], 0);
  }
  input.requestCast('no_such_spell');
  assert.equal(input.readInput()[19], 0);
});

test('self selection uses the appended bridge field and drains or cancels once', () => {
  const input = new InputState();
  input.selectPlayer = true;
  assert.equal(input.readInput()[13], 1);
  assert.equal(input.readInput()[13], 0);
  input.selectPlayer = true;
  input.cancel();
  assert.equal(input.readInput()[13], 0);
});

test('sends the cast buffer setting in field 22 on every frame', () => {
  const input = new InputState();
  assert.equal(input.readInput()[22], 0);
  input.setCastBuffer(400);
  assert.equal(input.readInput()[22], 400);
  assert.equal(input.readInput()[22], 400, 'a setting, not a one-shot press');
  input.setCastBuffer(Number.NaN);
  assert.equal(input.readInput()[22], 0);
});

test('sends the ground at cursor setting in field 23 on every frame (ADR 0101)', () => {
  const input = new InputState();
  assert.equal(input.readInput()[23], 0);
  input.setGroundAtCursor(true);
  assert.equal(input.readInput()[23], 1);
  assert.equal(input.readInput()[23], 1, 'a setting, not a one-shot press');
  input.setGroundAtCursor('yes');
  assert.equal(input.readInput()[23], 0);
});

test('sends the chosen class for practice in field 24 on every frame (ADR 0128)', () => {
  const input = new InputState();
  assert.equal(input.readInput()[24], 0, 'none until chosen');
  input.setPracticeClass(1);
  assert.equal(input.readInput()[24], 2, 'the wire index plus one');
  assert.equal(input.readInput()[24], 2, 'a setting, not a one-shot press');
  input.requestReset();
  assert.equal(input.readInput()[24], 2, 'kept across a reset');
  input.setPracticeClass(0);
  assert.equal(input.readInput()[24], 1);
  for (const bad of [null, -1, 1.5, 255, '1']) {
    input.setPracticeClass(bad);
    assert.equal(input.readInput()[24], 0, String(bad));
  }
});

test('sends the stat points for practice in fields 27 to 30 on every frame (ADR 0168)', () => {
  const input = new InputState();
  const sent = () => input.readInput().slice(27, 31);
  assert.deepEqual(sent(), [-1, -1, -1, -1], 'none until chosen');
  input.setPracticeStats({ castSpeed: 0, crit: 12, defense: 13, ruin: 5 });
  assert.deepEqual(sent(), [0, 12, 13, 5]);
  input.requestReset();
  assert.deepEqual(sent(), [0, 12, 13, 5], 'a setting, kept across a reset');
  for (const bad of [null, {}, { castSpeed: 1, crit: -1, defense: 0, ruin: 0 }, { castSpeed: 1.5, crit: 0, defense: 0, ruin: 0 }, { castSpeed: 1, crit: 1, defense: 1 }]) {
    input.setPracticeStats(bad);
    assert.deepEqual(sent(), [-1, -1, -1, -1]);
  }
});

test('cast codes are spell indices from the generated table, as the engine reads them (ADR 0093)', async () => {
  // The engine reads code n as `SpellId::from_index(n - 1)`; the Rust test
  // crates/arena-sim/tests/spell_tables.rs fails when this table is stale.
  SPELLS.forEach((spell, index) => assert.equal(spell.index, index, spell.id));
  assert.equal(new Set(SPELLS.map((spell) => spell.id)).size, SPELLS.length);
  const { readFile } = await import('node:fs/promises');
  const types = await readFile(new URL('../../web/src/generated/spells.d.ts', import.meta.url), 'utf8');
  const union = types.slice(types.indexOf('export type SpellKey ='), types.indexOf(';', types.indexOf('export type SpellKey =')));
  const keys = [...union.matchAll(/"(\w+)"/g)].map((match) => match[1]);
  assert.deepEqual(keys, SPELLS.map((spell) => spell.id));
  const input = new InputState();
  for (const [index, spell] of SPELLS.entries()) {
    input.requestCast(spell.id);
    assert.equal(input.readInput()[19], index + 1, spell.id);
  }
});

test('wheel notches are ABI field 31: one a mouse notch, few for a touchpad, drained once', () => {
  const input = new InputState();
  const notches = () => input.readInput()[31];
  // Mouse: every notch counts, however fast; up is positive.
  input.wheel(-100, 0, 1000);
  input.wheel(-100, 0, 1020);
  assert.equal(notches(), 2);
  assert.equal(notches(), 0);
  input.wheel(100, 0, 2000);
  assert.equal(notches(), -1);
  // Turned sideways by Shift: a notch, and no zoom.
  input.wheel(0, -100, 3000);
  const sideways = input.readInput();
  assert.deepEqual([sideways[8], sideways[31]], [0, 1]);
  input.wheel(0, 0, 3500);
  assert.equal(notches(), 0);
  // A touchpad's swipe of 250 ms, its fast middle too: three.
  for (let at = 4000; at <= 4250; at += 10) input.wheel(at > 4100 ? 80 : 6, 0, at);
  assert.equal(notches(), -3);
  input.wheel(100, 0, 5000);
  input.cancel();
  assert.equal(notches(), 0);
});
