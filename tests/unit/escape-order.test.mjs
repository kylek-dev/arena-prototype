import test from 'node:test';
import assert from 'node:assert/strict';
import { escapeStopsCast } from '../../web/src/domain/bindings/escape.ts';
import { InputState } from '../../web/input.js';
import { SPELLS } from '../../web/src/generated/spells.js';

const idle = { capturing: false, textEntry: false, casting: false };

test('Escape stops the current cast first', () => {
  assert.equal(escapeStopsCast({ ...idle, casting: true }), true);
});

test('without a cast, Escape is left to the panel and menu handlers', () => {
  assert.equal(escapeStopsCast(idle), false);
});

test('binding capture and text fields keep Escape even while casting', () => {
  assert.equal(escapeStopsCast({ ...idle, capturing: true, casting: true }), false);
  assert.equal(escapeStopsCast({ ...idle, textEntry: true, casting: true }), false);
});

test('a stop-casting request is ABI field 21, drains once and is cleared by cancel', () => {
  const input = new InputState();
  const before = input.readInput();
  assert.equal(before.length, 31);
  assert.equal(before[21], 0);
  input.requestStopCast();
  const stopped = input.readInput();
  assert.deepEqual(stopped.slice(0, 21), before.slice(0, 21));
  assert.equal(stopped[21], 1);
  assert.equal(input.readInput()[21], 0);
  input.requestStopCast();
  input.cancel();
  assert.equal(input.readInput()[21], 0);
});

test('a cast at a named unit is ABI field 26, drains once and is -1 by default', () => {
  const input = new InputState();
  const spell = SPELLS[0].id;
  const code = SPELLS[0].index + 1;
  const before = input.readInput();
  assert.equal(before[26], -1);
  // A plain cast names no unit.
  input.requestCast(spell);
  const plain = input.readInput();
  assert.equal(plain[19], code);
  assert.equal(plain[26], -1);
  input.requestCast(spell, 3);
  const named = input.readInput();
  assert.equal(named[19], code);
  assert.equal(named[26], 3);
  assert.deepEqual(named.slice(0, 19), before.slice(0, 19));
  assert.equal(input.readInput()[26], -1);
  // A later plain cast does not inherit the unit.
  input.requestCast(spell, 2);
  input.requestCast(spell);
  assert.equal(input.readInput()[26], -1);
  // Invalid units are ignored: the cast still goes, at the selection.
  for (const bad of [-1, 1.5, Number.NaN, '2', null]) {
    input.requestCast(spell, bad);
    const sent = input.readInput();
    assert.equal(sent[19], code);
    assert.equal(sent[26], -1);
  }
  // An unknown spell sends nothing, unit included; cancel clears it.
  input.requestCast('no_such_spell', 1);
  assert.equal(input.readInput()[26], -1);
  input.requestCast(spell, 1);
  input.cancel();
  assert.equal(input.readInput()[26], -1);
});
