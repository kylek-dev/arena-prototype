// Builds the game so that its code can change while it runs, and each saved
// change into a patch (ADR 0216). scripts/live-code.sh starts it; the pages
// reach it through Vite's dev server (scripts/live-code-server.mjs):
//
//   GET /state                    the engine to load and the patch to start with
//   GET /next?after=N&base=B&from=V   what happened since N, once something did;
//                                 for the page that started with version V of B
//   GET /older?version=V&of=1,4   where the functions of older patches are in V
//   GET /wasm/...                 the engine's files and the patches
//
// `dx` (Dioxus' command line tool) compiles and links. It watches a copy of
// the crates (workspace.mjs), so it sees a change when this hands it over, and
// each patch belongs to one known state of the source.
import { spawn } from "node:child_process";
import { existsSync, readFileSync, readdirSync, rmSync, statSync, watch } from "node:fs";
import { createServer } from "node:http";
import { createServer as createSocket } from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { faults, plain } from "./faults.mjs";
import { reasons, shape } from "./shape.mjs";
import { functions, slim } from "./wasm.mjs";
import { CRATES, RULES, carry, fill, keepExtra, listing } from "./workspace.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const home = path.join(root, "target/live-code");
const ws = path.join(home, "ws");
const engine = process.env.LIVE_CODE_ENGINE ?? "webgpu";
const dx = process.env.LIVE_CODE_DX;
const socket = path.join(home, "socket");
const say = (text) => console.log(`${new Date().toTimeString().slice(0, 8)} ${text}`);
const later = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// ---------------------------------------------------------------- the pages

/** The last things that happened, each with a number. */
const events = [];
let seq = 0;
const waiting = new Set();
function tell(event) {
  events.push({ seq: ++seq, ...event });
  if (events.length > 100) events.shift();
  for (const wake of waiting) wake();
  waiting.clear();
}

/** The build the pages load (`base`), and what was made of the source since. */
let base = "";
let folder = "";
let versions = [];
let status = "building";
const latest = () => versions.at(-1);

/** `event` as the page that started with version `from` of `of` has to see it. */
function forPage(event, of, from) {
  if (event.kind !== "patch") return event;
  if (event.base !== base) return undefined;
  const then = versions[from];
  const now = versions[event.version];
  const stale = of !== base || !then;
  return { ...event, reasons: stale ? [] : reasons(then.shapes, now.shapes), stale };
}

const slimmed = new Map();
function wasm(file) {
  if (!slimmed.has(file)) {
    // The names make a stack trace readable, and the engine twice as big.
    slimmed.set(file, slim(readFileSync(file), process.env.LIVE_CODE_NAMES ? ["name"] : []));
    const patches = [...slimmed.keys()].filter((each) => each.includes("-patch-"));
    if (patches.length > 3) slimmed.delete(patches[0]);
  }
  return slimmed.get(file);
}

const pages = createServer(async (req, res) => {
  const url = new URL(req.url ?? "", "http://live-code");
  const json = (what) => {
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify(what));
  };
  res.setHeader("Cache-Control", "no-store");
  if (url.pathname === "/state") {
    const table = latest()?.table;
    return json({ engine, status, base, seq, version: versions.length - 1, table, last: events.at(-1) });
  }
  if (url.pathname === "/next") {
    const after = Number(url.searchParams.get("after"));
    if (seq <= after) {
      await new Promise((resolve) => {
        waiting.add(resolve);
        setTimeout(resolve, 20000);
        res.on("close", resolve);
      });
    }
    const [of, from] = [url.searchParams.get("base"), Number(url.searchParams.get("from"))];
    // A daemon started anew counts from the beginning.
    const news = after > seq ? events : events.filter((event) => event.seq > after);
    return json({ seq, base, events: news.map((event) => forPage(event, of, from)).filter(Boolean) });
  }
  if (url.pathname === "/older") {
    // `subsecond` knows a function by its place in the engine as built; code
    // that came with a patch asks by its place in that one.
    const now = versions[Number(url.searchParams.get("version"))]?.slots ?? [];
    const places = (of) => [...(versions[of]?.slots ?? [])].flatMap((slot, id) => (slot && now[id] ? [[slot - 1, now[id] - 1]] : []));
    const of = (url.searchParams.get("of") ?? "").split(",").filter(Boolean);
    return json(Object.fromEntries(of.map((each) => [each, places(Number(each))])));
  }
  const file = path.join(folder, path.normalize(url.pathname));
  if (!folder || !url.pathname.startsWith("/wasm/") || !file.startsWith(folder) || !existsSync(file)) {
    res.statusCode = 404;
    return res.end();
  }
  // Said to be encoded, so that a proxy on the way does not compress it.
  res.setHeader("Content-Encoding", "identity");
  if (file.endsWith(".wasm")) {
    const bytes = wasm(file);
    res.setHeader("Content-Type", "application/wasm");
    res.setHeader("Content-Length", bytes.length);
    return res.end(bytes);
  }
  res.setHeader("Content-Type", "text/javascript");
  const text = readFileSync(file, "utf8");
  // dx's own start of the program comes last; the page starts it itself.
  res.end(text.split("\nglobalThis.__wasm_split_main_initSync")[0]);
});

// --------------------------------------------------------------------- dx

let child;
let port = 0;
let answer = () => {};
let lines = [];

/** The next thing dx says of those in `kinds`, or undefined after `ms`. */
function heard(kinds, ms) {
  return new Promise((resolve) => {
    const timer = ms && setTimeout(() => resolve(undefined), ms);
    answer = (kind, what) => {
      if (!kinds.includes(kind)) return;
      clearTimeout(timer);
      answer = () => {};
      resolve({ kind, what });
    };
  });
}

/** Hears dx out from now on; done once it is connected. */
async function listen(to) {
  const line = new WebSocket(`ws://127.0.0.1:${port}/_dioxus?build_id=0`);
  line.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.HotReload?.jump_table) answer("patch", message.HotReload.jump_table);
    else if (typeof message === "string") answer(message);
  };
  line.onerror = () => {};
  await new Promise((resolve) => {
    line.onopen = resolve;
    line.onclose = async () => {
      await later(300);
      if (child === to) await listen(to);
      resolve();
    };
  });
}

async function freePort() {
  const probe = createSocket();
  await new Promise((resolve) => probe.listen(0, "127.0.0.1", resolve));
  const { port: free } = probe.address();
  await new Promise((resolve) => probe.close(resolve));
  return free;
}

/** Starts dx, which builds the whole game first; true once that is done. */
async function start() {
  child?.kill("SIGINT");
  port = await freePort();
  const target = path.join(home, `target-${engine}`);
  const args = ["serve", "--web", "--hot-patch", "--package", "arena-live-code", "--profile", "live", "--features", engine];
  args.push("--addr", "127.0.0.1", "--port", String(port), "--open", "false", "--interactive", "false");
  args.push("--inject-loading-scripts", "false", "--json-output", "--verbose");
  const env = {
    ...process.env,
    PATH: `${path.dirname(dx)}:${process.env.PATH}`,
    CARGO_TARGET_DIR: target,
    // The wrapper that lets worktrees share caches moves the source elsewhere.
    RUSTC_WRAPPER: "",
    // Nothing is fetched and nothing reported.
    NO_DOWNLOADS: "1",
    TELEMETRY: "false",
    DX_TELEMETRY_ENABLED: "false",
  };
  const mine = spawn("bash", [path.join(root, "scripts/live-code/dx.sh"), dx, ...args], { cwd: ws, env, stdio: ["ignore", "pipe", "pipe"], detached: true });
  child = mine;
  lines = [];
  let rest = "";
  const read = (chunk) => {
    const all = (rest + chunk).split("\n");
    rest = all.pop();
    for (const text of all) {
      lines.push(text);
      if (lines.length > 2000) lines.splice(0, 1000);
      if (process.env.LIVE_CODE_LOG) console.log(text.slice(0, 2000));
      const place = /"root dir: |root dir: \\"([^"\\]+)/.exec(text)?.[1];
      if (place) folder = place;
      if (text.includes("Build completed successfully")) answer("built");
      if (/\bBuild failed\b/.test(text)) answer("FullReloadFailed");
    }
  };
  mine.stdout.setEncoding("utf8").on("data", read);
  mine.stderr.setEncoding("utf8").on("data", read);
  mine.on("exit", (code) => {
    if (child !== mine) return;
    child = undefined;
    answer("gone", code);
  });
  const { kind } = await heard(["built", "FullReloadFailed", "gone"]);
  if (kind !== "built") return false;
  await listen(mine);
  return true;
}

function stop() {
  const mine = child;
  child = undefined;
  try {
    if (mine) process.kill(-mine.pid, "SIGTERM");
  } catch {
    // Gone already.
  }
  rmSync(socket, { force: true });
}
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => (stop(), process.exit(0)));

// --------------------------------------------------------------- the source

const shapes = new Map();
const read = (file) => {
  if (!file.endsWith(".rs")) return;
  const at = path.join(root, file);
  if (existsSync(at)) shapes.set(file, shape(readFileSync(at, "utf8")));
  else shapes.delete(file);
};
let known = new Map();
/** Goes up with each file given to dx. */
let mark = 0;
/** Why the last change did not compile, until one does. */
let broken;
/** Files whose comments changed: they go along with the next change. */
const quiet = new Set();
const same = (one = new Map(), other = new Map()) => one.size === other.size && [...one].every(([key, { text }]) => other.get(key)?.text === text);
const NEEDS_START = /(?:^|\/)(?:Cargo\.toml|build\.rs)$/;

/** What differs from what dx was given last. */
function changes() {
  const now = listing(root);
  const found = [];
  for (const [file, { size, mtimeMs }] of now) {
    const was = known.get(file);
    if (!was || was.size !== size || was.mtimeMs !== mtimeMs) found.push(file);
  }
  for (const file of known.keys()) if (!now.has(file)) found.push(file);
  return { now, found };
}

let nudge = () => {};
/** Waits until something is saved and nothing has been for a moment. */
async function saved() {
  for (;;) {
    const { now, found } = changes();
    if (found.length) {
      await later(60);
      const again = changes();
      const same = (file) => again.now.get(file)?.mtimeMs === now.get(file)?.mtimeMs;
      if (again.found.length === found.length && found.every(same)) return { now, found };
      continue;
    }
    // Told by the watch; looked at anyway, for what a watch misses.
    await new Promise((resolve) => {
      nudge = resolve;
      setTimeout(resolve, 3000);
    });
  }
}

/** The JavaScript a file brings along: made with the engine, never patched. */
const bridge = (items = new Map()) =>
  [...items.values()].flatMap(({ kind, text }) => (kind === "other" && text.includes("wasm_bindgen") ? [text] : [])).join("\n");

/** A number for each function's name, the same in all patches. */
const ids = new Map();
/** The place of each function in a patch's part of the table, plus one. */
function placed(file) {
  const names = functions(readFileSync(file));
  for (const name of names.keys()) if (!ids.has(name)) ids.set(name, ids.size);
  const slots = new Int32Array(ids.size);
  for (const [name, slot] of names) slots[ids.get(name)] = slot + 1;
  return slots;
}

function record(table) {
  versions.push({ table, slots: table && placed(path.join(folder, table.lib)), shapes: new Map(shapes) });
  // A page fetches the newest; 30 MB each, they are not kept for long.
  const old = versions.at(-6)?.table;
  if (old) rmSync(path.join(folder, old.lib), { force: true });
  return versions.length - 1;
}

/** The whole game anew: at the start, and when no patch can be made. */
async function rebuild(why) {
  status = "building";
  tell({ kind: "building", why });
  say(why ? `building the game anew: ${why}` : "building the game (minutes the first time, half a minute later)");
  const begun = Date.now();
  known = fill(root, ws);
  shapes.clear();
  for (const file of known.keys()) read(file);
  if (!(await start())) {
    status = "failed";
    const errors = faults(lines);
    if (!errors.length) errors.push({ message: plain(lines.slice(-3).join("\n")).slice(-600) });
    say(`NOT built: ${errors[0].file ?? ""}:${errors[0].line ?? ""} ${errors[0].message}`);
    tell({ kind: "failed", errors, whole: true });
    return false;
  }
  slimmed.clear();
  ids.clear();
  versions = [];
  broken = undefined;
  base = String(Date.now());
  for (const file of readdirSync(path.join(folder, "wasm"))) if (file.includes("-patch-")) rmSync(path.join(folder, "wasm", file));
  record(undefined);
  status = "ready";
  const seconds = ((Date.now() - begun) / 1000).toFixed(0);
  say(`the game is ready (${seconds} s): reload the page`);
  tell({ kind: "built", base });
  await warm();
  return true;
}

/** A patch of nothing. Patches are another kind of machine code than the
 * game's own, so the first compiles the whole client; better now than when
 * somebody waits for it. */
async function warm() {
  const at = Date.now();
  const kinds = ["patch", "FullReloadFailed", "FullReloadStart", "gone"];
  let first;
  // dx may not be watching yet, or be slow to begin its first.
  for (let tries = 0; tries < 6 && !first; tries++) {
    const begun = heard(["HotPatchStart", ...kinds], 8000);
    carry(root, ws, "crates/arena-client/src/lib.rs", ++mark);
    first = await begun;
  }
  const end = first?.kind === "HotPatchStart" ? await heard(kinds) : first;
  while (await heard(["HotPatchStart"], 300)) await heard(kinds);
  const seconds = ((Date.now() - at) / 1000).toFixed(0);
  say(end?.kind === "patch" ? `changes are taken from now on (${seconds} s)` : `no first patch (${end?.kind ?? "no answer"}): the first change takes longer`);
}

async function patch({ now, found }) {
  const age = Math.max(...found.map((file) => now.get(file)?.mtimeMs ?? 0));
  const at = age ? Math.min(age, Date.now()) : Date.now();
  if (found.some((file) => NEEDS_START.test(file))) return rebuild(`${found.find((file) => NEEDS_START.test(file))} changed`);
  known = now;
  const rust = found.filter((file) => file.endsWith(".rs"));
  // A shader is live data's (ADR 0210); it goes along with the next Rust.
  if (!rust.length) return void found.forEach((file) => carry(root, ws, file));
  const before = new Map(rust.map((file) => [file, shapes.get(file)]));
  for (const file of rust) read(file);
  const differ = rust.filter((file) => !same(before.get(file), shapes.get(file)));
  for (const file of rust) differ.includes(file) ? quiet.delete(file) : quiet.add(file);
  if (!differ.length) {
    say("only comments, or tests");
    // What was wrong before still is.
    if (broken) return void failed(broken);
    return void tell({ kind: "same", files: rust });
  }
  for (const file of [...found.filter((each) => !rust.includes(each)), ...quiet]) carry(root, ws, file);
  quiet.clear();
  const give = () => {
    // dx says at once that it begins, but for a busy computer.
    const begun = heard(["HotPatchStart", "FullReloadStart", "gone"], 6000);
    for (const file of differ) carry(root, ws, file, ++mark);
    return begun;
  };
  const begun = give();
  if (differ.some((file) => bridge(shapes.get(file)) !== bridge(before.get(file)))) {
    return rebuild("the functions shared with the page changed");
  }
  say(`${differ.join(", ")} saved`);
  tell({ kind: "compiling", files: differ, ago: Date.now() - at });
  lines = [];
  if (!(await Promise.race([begun, later(700)]))) {
    // dx passes over what it cannot read.
    const errors = await unreadable(differ.map((file) => path.join(ws, file)));
    if (errors.length) return void failed(errors);
  }
  const first = (await begun) ?? (await give());
  if (!first) return rebuild("the patch builder does not answer");
  let { kind, what } = first;
  const end = () => heard(["patch", "FullReloadFailed", "FullReloadStart", "gone"]);
  if (kind === "HotPatchStart") ({ kind, what } = await end());
  if (kind === "patch") {
    broken = undefined;
    const rules = differ.some((file) => RULES.includes(file.split("/")[1]));
    do {
      const lib = `/wasm/${path.basename(what.lib)}`;
      const version = record({ ...what, lib });
      wasm(path.join(folder, lib));
      say(`patch ${version} after ${((Date.now() - at) / 1000).toFixed(1)} s`);
      tell({ kind: "patch", base, version, table: latest().table, files: differ, rules, ago: Date.now() - at });
      // Of files saved in one go dx may make a second patch, with them all.
      what = (await heard(["HotPatchStart"], 150)) && (await end()).what;
    } while (what?.lib);
  } else if (kind === "FullReloadFailed") {
    await later(50);
    failed(faults(lines));
  } else await rebuild(kind === "gone" ? "the patch builder stopped" : "this change cannot be made a patch");
}

function failed(errors) {
  if (!errors.length) errors.push({ message: plain(lines.slice(-3).join("\n")).slice(-600) });
  broken = errors;
  const [{ file, line, message }] = errors;
  say(`does not compile: ${file ?? "?"}:${line ?? "?"} ${message}`);
  tell({ kind: "failed", errors });
}

/** What rustfmt finds unreadable in `files`. */
async function unreadable(files) {
  const found = [];
  for (const file of files.filter((each) => existsSync(each))) {
    const text = await new Promise((resolve) => {
      const run = spawn("rustfmt", ["--edition", "2024", "--emit", "stdout"], { cwd: ws, stdio: ["pipe", "ignore", "pipe"] });
      let said = "";
      run.stderr.setEncoding("utf8").on("data", (part) => (said += part));
      run.on("close", () => resolve(said));
      run.on("error", () => resolve(""));
      run.stdin.end(readFileSync(file));
    });
    const [, message, line] = /^error(?:\[\w+\])?: (.*)\n\s*--> <stdin>:(\d+)/m.exec(text) ?? [];
    if (message) found.push({ file: path.relative(ws, file), line: Number(line), message });
  }
  return found;
}

// ---------------------------------------------------------------- the round

if (process.argv.includes("--lock")) {
  fill(root, ws);
  const cargo = spawn("cargo", ["metadata", "--format-version", "1"], { cwd: ws, stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, RUSTC_WRAPPER: "" } });
  await new Promise((resolve) => cargo.on("close", resolve));
  console.log(keepExtra(root, path.join(ws, "Cargo.lock")).join("\n"));
  process.exit(0);
}
fill(root, ws);
rmSync(socket, { force: true });
pages.listen(socket);
for (const crate of CRATES) watch(path.join(root, "crates", crate), { recursive: true }, () => nudge());
let good = await rebuild();
for (;;) {
  const what = await saved();
  // One thing after the other, so that a patch is of one state of the source.
  if (good) await patch(what);
  else good = await rebuild("another try");
  if (!child) good = false;
}
