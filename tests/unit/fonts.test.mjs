import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';

// The game bundles its own fonts (Alegreya, Marcellus, JetBrains Mono; OFL) so text is
// the same on every system and browser (the user's request of
// 2026-12-15): no stylesheet asks the system for a font of its own.

const root = new URL('../../web/src/', import.meta.url);
const files = (dir) =>
  readdirSync(dir).flatMap((name) => {
    const path = new URL(name, dir);
    return statSync(path).isDirectory() ? files(new URL(`${name}/`, dir)) : [path];
  });

test('the page loads the bundled fonts before any other style', () => {
  const main = readFileSync(new URL('app/main.tsx', root), 'utf8');
  const order = [
    '@fontsource-variable/alegreya/wght.css',
    '@fontsource/marcellus/400.css',
    '@fontsource-variable/jetbrains-mono/wght.css',
    '@radix-ui/themes/styles.css',
  ].map((name) => main.indexOf(`import "${name}";`));
  assert.ok(order.every((at) => at >= 0), 'a font or the Radix styles is not imported');
  assert.ok(order.slice(0, -1).every((at) => at < order.at(-1)));
  const pkg = JSON.parse(readFileSync(new URL('../../package.json', import.meta.url), 'utf8'));
  for (const name of ['@fontsource-variable/alegreya', '@fontsource/marcellus', '@fontsource-variable/jetbrains-mono'])
    assert.match(pkg.dependencies[name] ?? '', /^\d+\.\d+\.\d+$/, `${name} is not pinned`);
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
