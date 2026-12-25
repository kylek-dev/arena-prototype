// The voice guide's cheap checks (docs/decisions/0198-interface-text.md): the
// spelling and the words a player never reads. What is a text is told by its
// shape: words between tags, and any string with a space in it or an
// attribute a player reads. Names in code, ids, paths and comments are none.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { parseSync } from "vite";

const root = join(import.meta.dirname, "../..");
const read = (path) => readFileSync(join(root, path), "utf8");

const BRITISH =
  /\b(?:colou?red-|colour|grey|centre[ds]?|behaviou?r-|behaviour|cancell(?:ed|ing)|offence|defence|stabilis|organis|recognis|customis|favourite|armour|honour|metres?|licence)\w*/i;
/** Rule 7. "Kit", "build" and "anchor" are left to the reader: a player builds
 * Momentum, and code says the others in the same shapes a text has. */
const NEVER_SHOWN =
  /\b(?:seats?|tickets?|matchmaker|engine|snapshot|JSON|HTTP|WebGL2?|WebGPU|procedural|modifier|WorkOS|please|currently|at the moment)\b/i;

/** Shown to admins and developers alone, or read by nobody. */
const NOT_FOR_PLAYERS = [
  /^web\/src\/generated\//,
  /^web\/src\/dev\//,
  /^web\/src\/lab\//,
  /^web\/src\/features\/(?:admin|diagnostics|map-editor|proving|vfx-lab)\//,
  /^web\/src\/state\/map-editor\.ts$/,
];
/** A property or argument whose string a player reads though it is one word. */
const READ_ATTRIBUTES = new Set(["aria-label", "title", "label", "placeholder", "alt", "hint"]);

function files(dir) {
  return readdirSync(join(root, dir), { withFileTypes: true }).flatMap((entry) => {
    const path = `${dir}/${entry.name}`;
    if (entry.isDirectory()) return files(path);
    return /\.tsx?$/.test(entry.name) && !NOT_FOR_PLAYERS.some((no) => no.test(path)) ? [path] : [];
  });
}

/** Every text in a source file, with its line. */
function texts(path, source) {
  const { program, errors } = parseSync(path, source);
  assert.deepEqual(errors, []);
  const found = [];
  const add = (node, text) =>
    found.push({
      where: `${path}:${source.slice(0, node.start).split("\n").length}`,
      text: text.trim(),
    });
  const visit = (node, name) => {
    if (Array.isArray(node)) return node.forEach((child) => visit(child, name));
    if (!node || typeof node.type !== "string") return;
    if (/^(?:Import|ExportAll)/.test(node.type)) return;
    // What the console or a developer's error says is not on screen.
    if (node.type === "ThrowStatement") return;
    if (node.type === "CallExpression" && node.callee.object?.name === "console") return;
    if (node.type === "JSXText") return add(node, node.value);
    if (node.type === "JSXAttribute") {
      const attribute = String(node.name.name);
      return /^(?:className|style)$/.test(attribute) ? undefined : visit(node.value, attribute);
    }
    if (node.type === "Property") return visit(node.value, node.key.name ?? node.key.value);
    if (node.type === "TemplateLiteral") {
      const text = node.quasis.map((part) => part.value.cooked).join("…");
      if (/[a-z…] [a-z…]/i.test(text)) add(node, text);
      return visit(node.expressions);
    }
    if (node.type === "Literal") {
      if (typeof node.value !== "string") return;
      if (/\w \w/.test(node.value) || READ_ATTRIBUTES.has(name)) add(node, node.value);
      return;
    }
    // A choice between two texts is still that attribute's.
    const passes = /^(?:JSXExpressionContainer|ConditionalExpression|LogicalExpression)$/;
    for (const [key, child] of Object.entries(node))
      if (child && typeof child === "object")
        visit(child, passes.test(node.type) && key !== "test" ? name : undefined);
  };
  visit(program);
  return found;
}

const page = (path) =>
  read(path)
    .replace(/<!--[\s\S]*?-->|<(script|style)[\s\S]*?<\/\1>|<[^>]*>/g, (gone) =>
      gone.replace(/[^\n]/g, " "),
    )
    .split("\n")
    .map((text, i) => ({ where: `${path}:${i + 1}`, text: text.trim() }));

const all = () => [
  ...files("web/src").flatMap((path) => texts(path, read(path))),
  ...page("web/index.html"),
];
const hits = (list, pattern) =>
  list.filter(({ text }) => pattern.test(text)).map(({ where, text }) => `${where}: ${text}`);

test("the check reads texts and leaves code alone", () => {
  const source = `
    import x from "./colour seat";
    // a grey seat, please
    const id = "seat"; const colour = "grey";
    throw new Error("The seat is gone");
    const a = <p className="grey seat" title={x ? "Seat" : "Row"}>Take your seat</p>;
    const b = \`Your \${id} ticket is ready\`;`;
  assert.deepEqual(
    texts("a.tsx", source).map(({ text }) => text),
    ["Seat", "Row", "Take your seat", "Your … ticket is ready"],
  );
});

test("texts are spelled the American way", () => {
  assert.deepEqual(hits([...all(), ...page("web/privacy.html")], BRITISH), []);
});

test("no text says a word that is never shown to a player", () => {
  assert.deepEqual(hits(all(), NEVER_SHOWN), []);
});

test("no text has an em dash or an exclamation mark", () => {
  assert.deepEqual(hits(all(), /—|\w!(?:\s|$)/), []);
});
