import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';

// The game bundles its own fonts (app/fonts.ts; OFL) so text is
// the same on every system and browser (the user's request of
// 2026-12-15): no stylesheet asks the system for a font of its own.

const root = new URL('../../web/src/', import.meta.url);
const files = (dir) =>
  readdirSync(dir).flatMap((name) => {
    const path = new URL(name, dir);
    return statSync(path).isDirectory() ? files(new URL(`${name}/`, dir)) : [path];
  });

test('the page loads the bundled fonts before any other style, all pinned', () => {
  const main = readFileSync(new URL('app/main.tsx', root), 'utf8');
  const order = ['./fonts', '@radix-ui/themes/styles.css'].map((name) => main.indexOf(`import "${name}";`));
  assert.ok(order[0] >= 0 && order[0] < order[1]);
  const fonts = readFileSync(new URL('app/fonts.ts', root), 'utf8');
  const pkg = JSON.parse(readFileSync(new URL('../../package.json', import.meta.url), 'utf8'));
  const used = new Set([...fonts.matchAll(/import "(@fontsource[^/]*\/[^/]+)\//g)].map((m) => m[1]));
  assert.ok(used.size >= 8);
  for (const name of used) assert.match(pkg.dependencies[name] ?? '', /^\d+\.\d+\.\d+$/, `${name} is not pinned`);
});

test('every pair in Settings is in the stylesheet, of fonts the page loads', () => {
  const base = readFileSync(new URL('styles/base.css', root), 'utf8');
  const fonts = readFileSync(new URL('app/fonts.ts', root), 'utf8');
  const ids = [...readFileSync(new URL('domain/fonts.ts', root), 'utf8').matchAll(/id: "([a-z]+)"/g)].map((m) => m[1]);
  assert.equal(ids.length, 4);
  for (const id of ids) {
    const rule = base.match(new RegExp(`\\n\\[data-font="${id}"\\] \\{([^}]*)\\}`))?.[1] ?? '';
    const names = [...rule.matchAll(/"([^"]+)"/g)].map((m) => m[1]);
    assert.ok(names.length >= 1, `${id} has no fonts`);
    for (const name of names)
      assert.ok(fonts.includes(`/${name.replace(' Variable', '').toLowerCase().replaceAll(' ', '-')}/`), `${name} is not loaded`);
  }
});

test('every font-family names the bundled fonts, never a system stack', () => {
  const base = readFileSync(new URL('styles/base.css', root), 'utf8');
  assert.match(base, /--font-text:\s*"Alegreya Variable", serif;/);
  assert.match(base, /--font-display:\s*"Marcellus", serif;/);
  assert.match(base, /--font-mono:\s*"JetBrains Mono Variable", monospace;/);
  assert.match(base, /\.radix-themes\s*\{[^}]*--default-font-family:\s*var\(--font-text\);[^}]*--code-font-family:\s*var\(--font-mono\);/);
  const bad = [];
  for (const path of files(root).filter((p) => /\.(css|tsx?)$/.test(p.pathname))) {
    const source = readFileSync(path, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const [line] of source.matchAll(/font-family:[^;]+;/g))
      if (!/font-family:\s*(var\(--(font-text|font-display|font-mono|default-font-family)\)|inherit);/.test(line))
        bad.push(`${path.pathname.split('/web/src/')[1]}: ${line}`);
    for (const [line] of source.matchAll(/fontFamily:\s*[^,}\n]+/g)) bad.push(`${path.pathname.split('/web/src/')[1]}: ${line}`);
  }
  // The root rule itself names the variable.
  assert.deepEqual(bad, []);
});
