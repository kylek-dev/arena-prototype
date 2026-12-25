import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';

test('the live player cast bar never blocks pointer input over the arena', () => {
  const css = readFileSync(new URL('../../web/src/features/cast-bar/cast-bar.css', import.meta.url), 'utf8');
  assert.match(css, /\.placed:has\(\.player-cast-bar-live\)\s*\{\s*pointer-events:\s*none;/);
});

test('the player buff and debuff sections never block pointer input over the arena (ADR 0064)', () => {
  const css = readFileSync(new URL('../../web/src/features/auras/auras.css', import.meta.url), 'utf8');
  assert.match(css, /\.placed:not\(\.editing\):has\(\.player-auras\)\s*\{\s*pointer-events:\s*none;/);
  assert.match(css, /\.aura-icon\s*\{[^}]*pointer-events:\s*auto;/);
});

test('aura icons show no text cursor and keep their time under the icon (ADR 0064)', () => {
  const css = readFileSync(new URL('../../web/src/features/auras/auras.css', import.meta.url), 'utf8');
  const icon = css.match(/\.aura-icon\s*\{([^}]*)\}/)[1];
  // An arrow, never the text cursor: the system's or the game's own (its cursor art).
  assert.match(icon, /cursor:\s*(default|var\(--cursor-game-set\));/);
  assert.match(icon, /user-select:\s*none;/);
  assert.match(icon, /flex-direction:\s*column;/);
  const time = css.match(/\.aura-time\s*\{([^}]*)\}/)[1];
  assert.doesNotMatch(time, /position:\s*absolute/);
});

test('unit frame aura rows sit outside the frame so they never move it (ADR 0064)', () => {
  const css = readFileSync(new URL('../../web/src/features/auras/auras.css', import.meta.url), 'utf8');
  assert.match(css, /\.unit-auras\s*\{[^}]*position:\s*absolute;/);
  assert.match(css, /\.unit-auras:is\(\.target, \.focus\)\s*\{[^}]*top:\s*calc\(100% \+ 34px\)/);
});

test('the crowd control alert never blocks pointer input over the arena (ADR 0064)', () => {
  const css = readFileSync(new URL('../../web/src/features/auras/auras.css', import.meta.url), 'utf8');
  assert.match(css, /\.placed:not\(\.editing\):has\(\.control-alert\)\s*\{\s*pointer-events:\s*none;/);
});

test('dock windows share one size and open at the left middle, side by side', () => {
  // Declarations only: comments may explain what must not be there.
  const css = readFileSync(new URL('../../web/src/ui/dock.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const rule = (selector) => css.match(new RegExp(`${selector.replace('.', '\\.')}\\s*\\{([^}]*)\\}`))[1];
  const dock = rule('.window-dock');
  assert.match(dock, /top:\s*0/);
  assert.match(dock, /bottom:\s*0/);
  assert.match(dock, /left:\s*16px/);
  assert.match(dock, /display:\s*flex/);
  assert.match(dock, /align-items:\s*center/);
  // No transform on the dock or its windows: a transform makes them the
  // containing block of the fixed ⋮ menus, which then open off screen.
  assert.doesNotMatch(dock, /transform:/);
  assert.doesNotMatch(rule('.dock-window'), /transform:/);
  assert.doesNotMatch(rule('.dock-window-body'), /transform:/);
  const window = rule('.dock-window');
  // 400 × 680 px at 100% interface scale.
  assert.match(window, /width:\s*calc\(400px \* var\(--ui-scale, 1\)\)/);
  assert.match(window, /height:\s*min\(calc\(680px \* var\(--ui-scale, 1\)\)/);
  // Several open windows shrink to fit instead of overlapping.
  assert.match(window, /flex:\s*0 1 calc\(400px \* var\(--ui-scale, 1\)\)/);
});

test('the Queue tab stacks full-width bracket buttons', () => {
  const css = readFileSync(new URL('../../web/src/ui/dock.css', import.meta.url), 'utf8');
  assert.match(css, /\.play-queue-modes\s*\{[^}]*display:\s*grid/);
  assert.match(css, /\.play-queue-modes > \*\s*\{[^}]*width:\s*100%/);
  // The Play window uses Radix tabs; no hand-made tab styles remain.
  assert.doesNotMatch(css, /\.dock-tab/);
});

test('the Play window wears the kit tabs, as the Inventory does (ADR 0185)', () => {
  const tsx = readFileSync(
    new URL('../../web/src/features/launcher/PlayWindow.tsx', import.meta.url),
    'utf8',
  );
  assert.match(tsx, /className="play-window kit-tabbed"/);
  assert.match(tsx, /<Tabs\.Trigger [^>]*className="kit-tab"/);
});

test('a prompt opened from the floating Settings window lies over it', () => {
  const css = readFileSync(new URL('../../web/src/ui/panels.css', import.meta.url), 'utf8');
  const layer = (selector) =>
    Number(css.match(new RegExp(`(?:^|\\n)\\${selector} \\{[^}]*z-index: (\\d+)`))[1]);
  assert.ok(layer('.floating-dialog') < layer('.scrim'));
  assert.ok(layer('.scrim') < layer('.dialog'));
});

test('every window casts the same shadow (ADR 0185)', () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
  const obsidian = read('../../web/src/styles/obsidian.css');
  const windows = obsidian.match(/([^{}]*)\{[^}]*--window-stone:[^}]*box-shadow: var\(--window-shadow\)/)[1];
  for (const box of ['.dialog', '.dock-window', '.movable-window']) assert.ok(windows.includes(box));
  // A window with tabs draws it on a layer in front of them.
  const kit = read('../../web/src/styles/kit.css');
  assert.match(kit, /\.kit-tabbed::after\s*\{[^}]*box-shadow: var\(--window-shadow\)/);
});

test('the notification panel stacks its cards from the top center, without a transform', () => {
  const css = readFileSync(new URL('../../web/src/features/center/center.css', import.meta.url), 'utf8')
    .replace(/\/\*[\s\S]*?\*\//g, '');
  const panel = css.match(/\.center-panel\s*\{([^}]*)\}/)[1];
  assert.match(panel, /justify-content:\s*flex-start/);
  assert.match(panel, /align-items:\s*center/);
  assert.doesNotMatch(panel, /transform:/);
});

test('no stylesheet styles a bare chat channel class, which every chat line carries', () => {
  // Chat lines are `chat-line <channel>`: a rule for a bare `.hub` (or any
  // other channel name) elsewhere restyles every line of that channel, as
  // the hub window's `.hub { display: grid }` once did.
  
  const channels = ['public', 'match', 'team', 'spectator', 'whisper', 'hub', 'system'];
  const root = new URL('../../web/src/', import.meta.url);
  const files = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = new URL(name, dir);
      if (statSync(path).isDirectory()) walk(new URL(`${name}/`, dir));
      else if (name.endsWith('.css')) files.push(path);
    }
  };
  walk(root);
  for (const file of files) {
    const css = readFileSync(file, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const channel of channels) {
      // `.hub` not preceded by another class on the same compound selector
      // (`.chat-line.hub` is fine) and not part of a longer name (`.hub-panel`).
      const bare = new RegExp(`(^|[\\s,>+~])\\.${channel}(?![\\w-])`, 'm');
      assert.doesNotMatch(css, bare, `${file.pathname} styles a bare .${channel}`);
    }
  }
});


test('a unit frame keeps its size when a cast bar appears, so it never moves', () => {
  // Placement is a fraction of the free space, which depends on the frame's
  // size: the cast bar hangs outside the box and nothing resizes for it.
  const css = readFileSync(
    new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  assert.doesNotMatch(css, /\.unit-frame:has\([^)]*cast/);
  const hung = css.match(/\.unit-frame > \.part-castBar:not\(\.arena-cast\)\s*\{([^}]*)\}/)[1];
  assert.match(hung, /position:\s*absolute/);
  // Below the box, and below a second resource's trough (ADR 0094), which
  // a frame shows for as long as its unit has the class, not per cast.
  assert.match(hung, /top:\s*calc\(100% \+ 2px\);/);
});

test('frame glows never filter the visible frame art (a filter blurs a scaled frame)', () => {
  const read = (path) =>
    readFileSync(new URL(path, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  for (const path of [
    '../../web/src/features/unit-frames/unit-frames.css',
    '../../web/src/features/spectator/spectator.css',
  ]) {
    const css = read(path);
    // No rule on the art layer (::before) sets a filter or animates one.
    for (const [, selector, body] of css.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
      // The art layer itself: `.unit-frame` with classes or states, then ::before.
      if (/\.unit-frame(?:[.:][\w-]+|\([^)]*\))*::before\b/.test(selector)) {
        assert.doesNotMatch(body, /(^|[;\s])(filter|animation):/, `${path}: ${selector.trim()}`);
      }
    }
  }
  const css = read('../../web/src/features/unit-frames/unit-frames.css');
  // The copy sits behind the art: always a drop shadow, a glow on top when lit.
  const glow = css.match(/\.unit-frame::after\s*\{([^}]*)\}/)[1];
  assert.match(glow, /z-index:\s*-1/);
  assert.match(glow, /filter:\s*var\(--frame-shadow\)/);
  assert.match(css, /--frame-shadow:\s*drop-shadow\(/);
  assert.match(
    css,
    /\.unit-entry:hover \.unit-frame::after,[^{]*\{[^}]*filter:\s*var\(--frame-shadow\) drop-shadow\(/,
  );
});

test('cast fills sit inside the trough, and frame cast bars span the frame', () => {
  const css = readFileSync(
    new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  const track = css.match(/\.cast-track,\s*\.nameplate-cast\s*\{([^}]*)\}/)[1];
  // Each side's own inset: the art's trough has a lip inside the slice at
  // the top and left only, so equal insets left the fill off centre.
  const inset = (side) => Number(track.match(new RegExp(`--cast-trough-${side}:\\s*(\\d+)`))[1]);
  assert.ok(inset('top') > inset('bottom') && inset('left') > inset('right'));
  assert.equal(inset('top') - inset('bottom'), inset('left') - inset('right'));
  assert.match(
    track,
    /padding:\s*calc\(var\(--cast-s\) \* var\(--cast-trough-top\)\)\s*calc\(var\(--cast-s\) \* var\(--cast-trough-right\)\)\s*calc\(var\(--cast-s\) \* var\(--cast-trough-bottom\)\)\s*calc\(var\(--cast-s\) \* var\(--cast-trough-left\)\)/,
  );
  const hanging = css.match(/\.unit-frame > \.part-castBar:not\(\.arena-cast\)\s*\{([^}]*)\}/)[1];
  // From the portrait's outer edge to the bars' far end, not the bars' width.
  assert.match(hanging, /--cast-x:\s*var\(--socket-x\)/);
  assert.match(hanging, /--cast-w:\s*calc\(var\(--health-x\) \+ var\(--health-w\) - var\(--socket-x\)\)/);
});

test('cast fills run a horizontal gradient, and bar sparks stay small', () => {
  const css = readFileSync(
    new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  const fill = css.match(
    /:is\(\.cast-track, \.nameplate-cast\) :is\(\.cast-fill, \.nameplate-cast-fill\)\s*\{([^}]*)\}/,
  )[1];
  assert.match(fill, /linear-gradient\(\s*90deg,\s*var\(--pal-gold-2\)[\s\S]*var\(--pal-gold-5\) 100%/);
  const px = (rule, prop) => Number(css.match(new RegExp(`${rule}\\s*\\{[^}]*${prop}:\\s*([\\d.]+)px`))[1]);
  assert.ok(px('\\.bar-spark', 'width') <= 32);
  assert.ok(px('\\.cast-fill \\.bar-spark', 'width') <= 22);
  const spike = css.match(/\.bar-spark::after\s*\{[^}]*height:\s*calc\(100% \+ (\d+)px\)/)[1];
  assert.ok(Number(spike) <= 4);
  const plates = readFileSync(
    new URL('../../web/src/features/nameplates/nameplates.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  const plate = plates.match(/\.nameplate \.bar-spark\s*\{[^}]*width:\s*([\d.]+)px/)[1];
  assert.ok(Number(plate) <= 16);
});

test('dialogs and movable windows scroll their body, never their framed box', () => {
  const read = (path) =>
    readFileSync(new URL(path, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  const panels = read('../../web/src/ui/panels.css');
  const rule = (css, selector) =>
    css.match(new RegExp(`(?:^|\\n)${selector.replace(/[.]/g, '\\.')}\\s*\\{([^}]*)\\}`))[1];
  // The stone frame is the box's ::before (inset 0): a scrolling box would
  // carry it away with its content.
  for (const box of ['.dialog', '.movable-window']) {
    assert.match(rule(panels, box), /overflow:\s*hidden/, box);
    assert.match(rule(panels, box), /flex-direction:\s*column/, box);
  }
  for (const body of ['.dialog-body', '.window-body']) {
    assert.match(rule(panels, body), /overflow:\s*auto/, body);
    assert.match(rule(panels, body), /min-height:\s*0/, body);
  }
  const settings = read('../../web/src/features/settings/settings.css');
  assert.match(rule(settings, '.settings-dialog .dialog-body'), /overflow:\s*hidden/);
  assert.match(rule(settings, '.settings-scroll'), /overflow:\s*auto/);
});

test('bar text set to show on mouseover hides until the frame is hovered or focused', () => {
  const css = readFileSync(
    new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  assert.match(css, /\.unit-frame\.bar-text-hover \.bar-value\s*\{[^}]*opacity:\s*0/);
  const shown = css.match(/([^{}]*)\{\s*opacity:\s*1;\s*\}/g).join('\n');
  assert.match(shown, /\.unit-frame\.bar-text-hover:hover \.bar-value/);
  assert.match(shown, /:is\(\.unit-entry, \.spectator-unit-entry\):is\(:hover, :focus-visible\)/);
});

test('low resource keeps a steady cue when motion is reduced', () => {
  const css = readFileSync(
    new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  const reduced = css.slice(css.indexOf('@media (prefers-reduced-motion: reduce)'));
  assert.match(reduced, /\.unit-frame\.low-resource \.resource-track\s*\{[^}]*border-color:\s*var\(--spark\)/);
});

test('nameplate settings reach the plates through the layer: scale, colours, target marks', () => {
  const css = readFileSync(
    new URL('../../web/src/features/nameplates/nameplates.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  // One size on screen at any zoom (the user, 2026-12-24): the interface
  // scale, times the plates' own setting and the target's.
  assert.match(
    css,
    /scale\(\s*calc\(\s*var\(--ui-scale, 1\)\s*\*\s*var\(--plate-scale, 1\)\s*\*\s*var\(--plate-target-scale\)\s*\)\s*\)/,
  );
  assert.match(css, /\.nameplate-fill\s*\{[^}]*--bar-color:\s*var\(--plate-enemy, var\(--pal-ember-3\)\)/);
  assert.match(css, /\.nameplate\.friendly \.nameplate-fill\s*\{[^}]*--bar-color:\s*var\(--plate-friendly,/);
  assert.match(css, /\.nameplates\[data-highlight="none"\] button\.nameplate\[aria-pressed="true"\]::before\s*\{[^}]*display:\s*none/);
  const glow = css.match(/\.nameplates\[data-highlight="glow"\] button\.nameplate\[aria-pressed="true"\]::before\s*\{([^}]*)\}/)[1];
  assert.match(glow, /animation:\s*none/);
  assert.match(glow, /box-shadow:/);
  assert.match(css, /\.nameplates\.enlarge-target button\.nameplate\[aria-pressed="true"\]\s*\{[^}]*--plate-target-scale:\s*1\.2/);
  assert.match(css, /\.nameplates\.fade-others button\.nameplate:not\(\[aria-pressed="true"\]\)\s*\{[^}]*opacity/);
  // Low health still overrides any chosen colour.
  assert.match(css, /\.nameplate\.low-health \.nameplate-fill\s*\{[^}]*--bar-color:\s*var\(--pal-ember-3\)/);
});

test('the layout grid lies under the frames being edited and never takes the pointer', () => {
  const css = readFileSync(new URL('../../web/src/ui/placement.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const grid = css.match(/\.layout-grid\s*\{([^}]*)\}/)[1];
  const editing = css.match(/\.placed\.editing\s*\{([^}]*)\}/)[1];
  assert.match(grid, /pointer-events:\s*none/);
  const z = (body) => Number(body.match(/z-index:\s*(\d+)/)[1]);
  assert.ok(z(grid) < z(editing));
});

test('cast labels sit over the fill, sized to it, and nameplate fills round less than the plate', () => {
  const read = (path) =>
    readFileSync(new URL(path, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  const frames = read('../../web/src/features/unit-frames/unit-frames.css');
  const label = frames.match(/:is\(\.cast-label, \.nameplate-cast-label\)\s*\{([^}]*)\}/)[1];
  assert.match(
    label,
    /inset:\s*calc\(var\(--cast-s\) \* var\(--cast-trough-top\)\)\s*calc\(var\(--cast-s\) \* var\(--cast-trough-right\)\)\s*calc\(var\(--cast-s\) \* var\(--cast-trough-bottom\)\)\s*calc\(var\(--cast-s\) \* var\(--cast-trough-left\)\)/,
  );
  assert.match(label, /font-size:\s*max\(8px, calc\(var\(--cast-h\) \* 0\.34\)\)/);
  // Neither label rule puts it back over the whole trough.
  for (const [, body] of frames.matchAll(/\n\.cast-label\s*\{([^}]*)\}/g)) assert.doesNotMatch(body, /inset:/);
  const plates = read('../../web/src/features/nameplates/nameplates.css');
  // Rounded outside; inside the 1 px border, the fill and its shading
  // share one radius, below the 2 px the border leaves.
  const px = (name) => Number(plates.match(new RegExp(`${name}:\\s*(\\d+)px`))[1]);
  assert.ok(px('--plate-radius') > 0);
  assert.ok(px('--plate-inner-radius') < px('--plate-radius') - 1);
  assert.match(plates, /button\.nameplate::after,\s*\.nameplate-cast::after\s*\{[^}]*border-radius:\s*var\(--plate-inner-radius/);
  assert.match(plates, /\.nameplate-fill,\s*\.nameplate-cast-fill\s*\{[^}]*border-radius:\s*var\(--plate-inner-radius/);
  assert.doesNotMatch(plates, /\.nameplate-cast-label\s*\{[^}]*inset:/);
});

test('the class dropdown shows the class colour on the name, never an edge stripe or a circle (ADR 0097)', () => {
  // Declarations only: comments may explain what must not be there.
  const css = readFileSync(
    new URL('../../web/src/features/class-picker/class-select.css', import.meta.url),
    'utf8',
  ).replace(/\/\*[\s\S]*?\*\//g, '');
  assert.doesNotMatch(css, /border-(left|right|top|bottom)\s*:/);
  assert.doesNotMatch(css, /inset/);
  assert.doesNotMatch(css, /border-radius:\s*(50%|999)/);
  assert.doesNotMatch(css, /(^|[\s;{])transform:/);
  assert.match(css, /\.class-label-name\s*\{[^}]*color:\s*var\(--class-colour\)/);
});

test('aura edges take one palette colour per dispel type, all four sides (ADR 0105)', () => {
  const css = readFileSync(new URL('../../web/src/features/auras/auras.css', import.meta.url), 'utf8');
  const colours = {
    magic: '--pal-sky-5',
    poison: '--pal-leaf-5',
    curse: '--pal-arcane-5',
    bleed: '--pal-ember-3',
    none: '--pal-night-9',
  };
  for (const [type, colour] of Object.entries(colours)) {
    assert.match(
      css,
      new RegExp(
        `\\.aura-icon\\[data-dispel="${type}"\\],\\s*\\.dispel-type\\[data-dispel="${type}"\\]\\s*\\{\\s*--aura-line: var\\(${colour}\\);`,
      ),
    );
  }
  // The line is an inset ring on every side, never a one-edge stripe, and
  // only palette variables colour it.
  assert.match(css, /inset 0 0 0 1px var\(--aura-line\)/);
  assert.doesNotMatch(css, /#[0-9a-f]{3,8}\b/i);
});

test('the Play window keeps its tab row while a tall tab scrolls under it', () => {
  // A tall panel once squeezed Radix's tab list,
  // which scrolls sideways and so may shrink to nothing, and slid over it.
  const css = readFileSync(new URL('../../web/src/ui/dock.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const rule = (selector) => css.match(new RegExp(`${selector.replaceAll('.', '\\.')}\\s*\\{([^}]*)\\}`))[1];
  assert.match(rule('.play-tabs'), /flex-direction:\s*column/);
  assert.match(rule('.play-tabs-list'), /flex:\s*none/);
  const panel = rule('.play-tab-panel');
  assert.match(panel, /flex:\s*1 1 0;/);
  assert.match(panel, /min-height:\s*0/);
  assert.match(panel, /overflow-y:\s*auto/);
  const tsx = readFileSync(new URL('../../web/src/features/launcher/PlayWindow.tsx', import.meta.url), 'utf8');
  assert.match(tsx, /<Tabs\.List className="play-tabs-list kit-tabs"/);
  assert.match(tsx, /<Tabs\.Content [^>]*className="play-tab-panel"/);
});

test('a crowd control icon fills the round portrait socket, its seconds over it', () => {
  // The user's request of 2026-12-18 (a small icon over the number before).
  const css = readFileSync(new URL('../../web/src/features/auras/auras.css', import.meta.url), 'utf8');
  const rule = (part) =>
    css.match(new RegExp(`\\.unit-socket \\.unit-status\\.crowd-control \\.${part}\\s*\\{([^}]*)\\}`))[1];
  const icon = rule('spell-icon');
  assert.match(icon, /position:\s*absolute;/);
  assert.match(icon, /inset:\s*0;/);
  assert.match(icon, /width:\s*100%;/);
  assert.match(icon, /height:\s*100%;/);
  assert.match(icon, /border-radius:\s*50%;/);
  assert.match(icon, /object-fit:\s*cover;/);
  const time = rule('status-time');
  assert.match(time, /inset:\s*0;/);
  assert.match(time, /place-items:\s*center;/);
  // Above the icon.
  const units = readFileSync(new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url), 'utf8');
  const base = units.match(/\.unit-socket \.unit-status \.status-time\s*\{([^}]*)\}/)[1];
  assert.match(base, /position:\s*absolute;/);
  const layer = (css) => Number(css.match(/z-index:\s*(\d+);/)[1]);
  assert.ok(layer(base) > layer(icon));
});

test('a unit frame is the same size with and without a second resource (ADR 0094)', () => {
  const css = readFileSync(new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const art = readFileSync(new URL('../../web/src/features/unit-frames/unit-frame-art.css', import.meta.url), 'utf8');
  // Every frame keeps room below it for the difference between its form's
  // height and the tallest form of its kind, so frame plus room is the same
  // with and without a second resource's trough (the user's art of
  // 2026-12-15, `.two-resources`).
  assert.match(
    css,
    /\.unit-frame\s*\{[^}]*--second-room:\s*calc\(272px \* var\(--art-share\) \* \(var\(--frame-tall\) - var\(--art-tall\)\)\);[^}]*margin-bottom:\s*var\(--second-room\);/,
  );
  const vars = (selector) => {
    const body = art.match(new RegExp(`(?:^|\\}|\\*/)\\s*${selector}\\s*\\{([^}]*)\\}`))?.[1] ?? '';
    return Object.fromEntries([...body.matchAll(/--([\w-]+):\s*([^;]+);/g)].map(([, k, v]) => [k, v.trim()]));
  };
  for (const [one, two] of [
    ['\\.unit-frame', '\\.unit-frame\\.two-resources'],
    ['\\.unit-frame\\.bare', '\\.unit-frame\\.bare\\.two-resources'],
  ]) {
    const a = vars(one);
    const b = { ...a, ...vars(two) };
    // As wide (the same share), and each form's height plus its room is the
    // kind's tallest.
    assert.equal(b['art-share'], a['art-share']);
    const tallest = Number(a['frame-tall']);
    assert.ok(tallest >= Number(a['art-tall']) && tallest >= Number(b['art-tall']));
    assert.equal(tallest, Math.max(Number(a['art-tall']), Number(b['art-tall'])));
    // The art's height is its ratio's.
    for (const v of [a, b]) {
      const [w, h] = v['art-ratio'].split('/').map(Number);
      assert.ok(Math.abs(h / w - Number(v['art-tall'])) < 1e-4);
    }
    // The two-resource form places the second trough's bar.
    for (const part of ['x', 'y', 'w', 'h']) assert.match(b[`second-${part}`] ?? '', /^\d+\.\d+%$/);
  }
  // The two-resource state sets no size of its own on the frame (rules for
  // parts inside it, such as its bars' text, may).
  for (const [, selectors, block] of css.matchAll(/(?:^|\})\s*([^{}]*)\{([^}]*)\}/g)) {
    const onFrame = selectors.split(',').some((selector) => /\.two-resources(::?[\w-]+)?$/.test(selector.trim().split(/\s+/).pop()));
    if (onFrame) assert.doesNotMatch(block, /(^|[\s;])(margin|padding|height|width|min-height|aspect-ratio)[\w-]*:/);
  }
  // The bar sits in the art's third trough, mirrored with its frame.
  const block = (selector) => css.match(new RegExp(`(?:^|\\})\\s*${selector}\\s*\\{([^}]*)\\}`))?.[1] ?? '';
  const trough = block('\\.second-resource');
  assert.match(trough, /position:\s*absolute;/);
  assert.match(trough, /left:\s*var\(--second-x\);[^]*top:\s*var\(--second-y\);[^]*width:\s*var\(--second-w\);[^]*height:\s*var\(--second-h\);/);
  assert.match(block('\\.unit-frame\\.mirrored \\.second-resource'), /left:\s*calc\(100% - var\(--second-x\) - var\(--second-w\)\);/);
  assert.match(css, /\.unit-frame > \.part-castBar:not\(\.arena-cast\)\s*\{[^}]*top:\s*calc\(100% \+ 2px\);/);
  assert.match(css, /\.opponent-list \.unit-frame\s*\{\s*margin-bottom:\s*calc\(33px \+ var\(--second-room\)\);/);
});

test("the Wildkeeper's Life Essence bar has a swatch of its own, not another bar's or the friendly frame glow's (ADR 0108)", () => {
  // Declarations only: comments may name other swatches.
  const css = readFileSync(new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const fill = css.match(/:is\(\.resource-track, \.second-resource-track\)\[data-resource="LifeEssence"\]\s*\{([^}]*)\}/)[1];
  const essence = fill.match(/--bar-color:\s*var\(--pal-([a-z]+-\d+)\)/)[1];
  assert.equal(essence, 'leaf-6');
  const bars = [...css.matchAll(/--bar-color:\s*var\(--pal-([a-z]+-\d+)\)/g)].map((m) => m[1]);
  assert.equal(bars.filter((bar) => bar === essence).length, 1);
  assert.notEqual(css.match(/--side:\s*var\(--pal-([a-z]+-\d+)\)/)[1], essence);
});

test("every shipped class's resources have a bar colour of their own (the user's request of 2026-12-15)", async () => {
  const { CLASSES } = await import('../../web/src/generated/spells.js');
  const css = readFileSync(new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const colour = new Map(
    [...css.matchAll(/:is\(\.resource-track, \.second-resource-track\)\[data-resource="(\w+)"\]\s*\{([^}]*)\}/g)].map(
      ([, id, block]) => [id, block.match(/--bar-color:\s*var\(--pal-([a-z]+-\d+)\)/)?.[1]],
    ),
  );
  for (const row of CLASSES.filter((row) => !row.fixture && row.playable && !row.customOnly)) {
    const ids = row.resources.map((resource) => resource.id);
    for (const id of ids) assert.ok(colour.get(id), `${row.id}'s ${id} has no bar colour`);
    // A class's two bars never share a colour, and neither is health's green.
    assert.equal(new Set(ids.map((id) => colour.get(id))).size, ids.length, `${row.id}'s bars share a colour`);
    for (const id of ids) assert.notEqual(colour.get(id), 'leaf-4', `${row.id}'s ${id} is health's green`);
  }
  // No two different resources share a colour.
  const used = [...colour.values()];
  assert.equal(new Set(used).size, used.length);
});

test("the thin resource bars' text is sized from the bar's own height, inside its trough (the user's report of 2026-12-15)", () => {
  const css = readFileSync(new URL('../../web/src/features/unit-frames/unit-frames.css', import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const thin = ':is\\(|\\.second-resource-track,\\s*\\.unit-frame\\.two-resources \\.resource-track';
  assert.match(css, new RegExp(`${thin.split('|')[1]}\\s*\\{[^}]*container-type:\\s*size;`));
  const text = css.match(
    /\.second-resource-track \.bar-value,\s*\.unit-frame\.two-resources \.resource-track \.bar-value\s*\{([^}]*)\}/,
  )?.[1];
  assert.ok(text, 'no rule for the thin bars\' text');
  // A share of the bar's height, never a fixed size that spills over thin troughs.
  assert.match(text, /font-size:\s*\d+cqh;/);
  assert.doesNotMatch(text, /font-size:\s*[\d.]+px/);
  // Centred by the digits' own height (cap to baseline), whatever the
  // system font, with no fixed nudge that suits one font only.
  assert.match(text, /text-box:\s*trim-both cap alphabetic;/);
  assert.doesNotMatch(text, /padding/);
  // The finisher notch keeps to the rims.
  assert.match(
    css,
    /:is\(\.second-resource-track, \.unit-frame\.two-resources \.resource-track\) \.resource-mark\s*\{[^}]*--notch:\s*2px;[^}]*top:\s*-1px;[^}]*bottom:\s*-1px;/,
  );
});

test('the stone kit is opt-in, and every picture it names is there (ADR 0185)', () => {
  const read = (path) =>
    readFileSync(new URL(path, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  // Every rule needs a `kit-` class: a window without one keeps its look.
  const kit = read('../../web/src/styles/kit.css');
  for (const [, selectors] of kit.matchAll(/([^{}]+)\{[^{}]*\}/g))
    for (const selector of selectors.split(/,(?![^()]*(?:\([^()]*\)[^()]*)*\))/))
      assert.match(selector, /\.kit-/, `${selector.trim()} applies without a kit class`);
  const art = read('../../web/src/styles/kit-art.css');
  const urls = [...art.matchAll(/url\("([^"]+)"\)/g)].map((match) => match[1]);
  assert.ok(urls.length > 0);
  for (const url of urls)
    assert.ok(statSync(new URL(url, new URL('../../web/src/styles/', import.meta.url))).size > 0);
  for (const [name] of kit.matchAll(/(?<=var\()--kit-[a-z-]+(?:-slice|-width|-size)(?=\))/g))
    assert.ok(art.includes(`${name}:`), `${name} is not in kit-art.css`);
});

test("no rule clips a dock window itself: its tabs and shadow lie outside it (the user's report of 2026-12-24)", () => {
  const root = new URL('../../web/src/', import.meta.url);
  const files = readdirSync(root, { recursive: true });
  const windows = new Set(['dock-window', 'kit-panel', 'kit-tabbed']);
  for (const file of files.filter((name) => name.endsWith('.tsx')))
    for (const [tag] of readFileSync(new URL(file, root), 'utf8').matchAll(/<DockWindow\b[\s\S]*?>\n/g))
      for (const [name] of tag.matchAll(/(?<=className=[^\n]*)[a-z]+(?:-[a-z]+)*-window\b/g)) windows.add(name);
  assert.ok(windows.has('play-window') && windows.has('friends-window') && windows.has('inventory-window'));
  // The last part of the selector is the window, not something inside it.
  const itself = new RegExp(`\\.(?:${[...windows].join('|')})(?![\\w-])[^\\s>+~]*$`);
  for (const file of files.filter((name) => name.endsWith('.css'))) {
    const css = readFileSync(new URL(file, root), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const [, selectors, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g))
      if (/(?:^|[;\s])(?:overflow(?:-[xy])?|clip-path|contain|mask(?:-image)?):/.test(body))
        for (const selector of selectors.split(','))
          assert.doesNotMatch(selector.trim(), itself, `${file}: ${selector.trim()} clips its window`);
  }
});

test('unit frames are as large as the default layout\'s test takes them to be (ADR 0202)', () => {
  // tests/domain/default-layout.test.ts places frames of this size.
  const read = (path) =>
    readFileSync(new URL(`../../web/src/features/unit-frames/${path}`, import.meta.url), 'utf8').replace(
      /\/\*[\s\S]*?\*\//g,
      '',
    );
  const css = read('unit-frames.css');
  const art = read('unit-frame-art.css');
  assert.match(css, /width:\s*calc\(272px \* var\(--art-share\)\)/);
  assert.match(css, /\.opponent-list \.unit-frame\s*\{\s*margin-bottom:\s*calc\(33px \+ var\(--second-room\)\);/);
  assert.match(css, /margin-top:\s*calc\(var\(--list-gap, 41px\) - 33px\)/);
  assert.match(css, /--cast-h:\s*29px;/);
  assert.equal(Number(art.match(/--frame-tall:\s*([\d.]+);/)[1]), 0.35072);
  // The two forms are painted nearly alike in shape: a few px at most.
  const [, w, h] = art.match(/--art-ratio:\s*(\d+)\s*\/\s*(\d+);/).map(Number);
  const room = 272 * 0.35072 - 272 / (w / h);
  assert.ok(room >= 0 && room < 5, `room ${room}`);
});
