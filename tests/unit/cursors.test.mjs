import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';

const web = new URL('../../web/src/', import.meta.url);
const read = (path) => readFileSync(new URL(path, web), 'utf8');
const files = readdirSync(web, { recursive: true }).filter((path) => /\.(css|tsx?)$/.test(path));
const TOKENS = 'styles/cursor-art.css';
const tokens = [...read(TOKENS).matchAll(/(--cursor-[\w-]+):\s*([^;]+);/g)];

/** The cursors `text` asks for: CSS declarations and script assignments. */
function asked(text) {
  const plain = text.replace(/\/\*[\s\S]*?\*\//g, '');
  return [
    ...plain.matchAll(/(?<![\w-])cursor:\s*([^;}\n]+)/g),
    ...plain.matchAll(/--cursor-[\w-]+:\s*([^;}]+)/g),
    ...plain.matchAll(/style\.cursor\s*=\s*([^;\n]+)/g),
    ...plain.matchAll(/setProperty\(\s*["']cursor["'],\s*([^)]+)\)/g),
  ].map((match) => match[1].trim().replace(/^["'`]|["'`],?$/g, ''));
}
const SYSTEM =
  /^(auto|default|pointer|text|vertical-text|move|grab|grabbing|not-allowed|no-drop|wait|progress|help|crosshair|cell|copy|alias|context-menu|all-scroll|zoom-in|zoom-out|([nsew]{1,4}|col|row)-resize)\b/;

test('the page never asks for a system cursor', () => {
  assert.ok(SYSTEM.test('nwse-resize') && SYSTEM.test('pointer !important'));
  assert.deepEqual(asked('a { cursor: grab; } x.style.cursor = "move";'), ['grab', 'move']);
  for (const path of files.filter((path) => path !== TOKENS))
    for (const value of asked(read(path)))
      assert.ok(!SYSTEM.test(value) && !/url\(/.test(value), `${path}: cursor ${value}`);
});

test('every cursor named is one of ours, sharp at 1x and 2x, on one click point', () => {
  const known = new Set(tokens.map(([, name]) => name));
  const radix = [...read('styles/base.css').matchAll(/^\s*(--cursor-[\w-]+):/gm)].map((m) => m[1]);
  for (const path of files)
    for (const [, name] of read(path).matchAll(/var\((--cursor-[\w-]+)/g))
      assert.ok(known.has(name) || radix.includes(name), `${path}: ${name}`);
  const points = new Set();
  for (const [, name, value] of tokens) {
    const images = [...value.matchAll(/url\("([^"]+)"\)\s*([12])x/g)];
    assert.deepEqual(images.map((image) => image[2]), ['1', '2'], name);
    for (const [, url, scale] of images) {
      const file = new URL(url, new URL(TOKENS, web));
      assert.ok(existsSync(file), url);
      // A PNG's size: browsers drop a cursor over 32 px near the window's edge.
      const png = readFileSync(file);
      for (const at of [16, 20]) assert.ok(png.readUInt32BE(at) <= 32 * scale, url);
    }
    points.add(value.match(/\)\s*(\d+)\s+(\d+),\s*auto$/)?.slice(1).join(' '));
  }
  assert.equal(points.size, 1, [...points].join(' | '));
  assert.ok(!points.has(undefined));
});

test('every cursor Radix Themes takes from a variable is set', () => {
  const css = readFileSync(
    new URL('../../node_modules/@radix-ui/themes/styles.css', import.meta.url),
    'utf8',
  );
  const base = read('styles/base.css');
  for (const name of new Set([...css.matchAll(/var\((--cursor-[\w-]+)/g)].map((m) => m[1])))
    assert.match(base, new RegExp(`\\s${name}:`), name);
});
