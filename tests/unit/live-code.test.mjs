// The tool that lets a running game take changed Rust code (ADR 0216): what a
// change means for what is in memory, and the workspace it is built in.
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { liveCodeMiddleware } from "../../scripts/live-code-server.mjs";
import { faults } from "../../scripts/live-code/faults.mjs";
import { reasons, shape, tokens } from "../../scripts/live-code/shape.mjs";
import { functions, slim } from "../../scripts/live-code/wasm.mjs";
import { CRATES, carry, fill, lock, manifest } from "../../scripts/live-code/workspace.mjs";
import { repositoryRoot } from "../../scripts/map-editor-server.mjs";

const why = (old, now) =>
  reasons(new Map([["a.rs", shape(old)]]), new Map([["a.rs", shape(now)]])).map(({ what }) => what);

test("words keep their lines, and comments and brackets in text do not count", () => {
  const text = `fn a<'a>() { /* } /* } */ */ let c = '{'; let s = "}\\"}"; // }\n let r = r#"}"}"#; }\nstruct B;`;
  const words = tokens(text);
  assert.deepEqual(words.at(-3), { word: "struct", line: 3 });
  assert.deepEqual([...shape(text).values()].map(({ name }) => name), ["a", "B"]);
});

test("what a function does may change while the game runs", () => {
  assert.deepEqual(why("fn a() { 1 }", "fn a() { 2 }"), []);
  assert.deepEqual(why("fn a(x: u32) {}", "fn a(x: f32, y: f32) {}"), [], "its callers are compiled with it");
  assert.deepEqual(why("impl B { fn a(&self) { 1 } }", "impl B { fn a(&self) { 2 } fn c() {} }"), []);
  assert.deepEqual(why("const A: f32 = 1.0; fn a() {}", "const A: f32 = 2.0; fn a() {}"), []);
  assert.deepEqual(why("struct A { x: u8 }", "/// Said.\nstruct A { x: u8 } // more"), []);
  assert.deepEqual(why("fn a() {}", "struct New { x: u8 } fn a() {}"), [], "nothing is of a new type yet");
  assert.deepEqual(why("fn a() {}", "fn a() {} #[cfg(test)] mod tests { struct T; }"), []);
});

test("a type in memory keeps its shape until the page is loaded anew", () => {
  assert.deepEqual(why("struct A { x: u8 }", "struct A { x: u8, y: u8 }"), ["A"]);
  assert.deepEqual(why("struct A(u8);", "struct A(u16);"), ["A"]);
  assert.deepEqual(why("mod m { enum A { B, C } }", "mod m { enum A { C, B } }"), ["A"]);
  assert.deepEqual(why("type A = u8;", "type A = u16;"), ["A"]);
  assert.deepEqual(why("trait A { fn a(&self) { 1 } }", "trait A { fn a(&self) { 2 } }"), []);
  assert.deepEqual(why("trait A { fn a(&self); }", "trait A { fn b(&self); fn a(&self); }"), ["A"]);
  assert.deepEqual(why("fn a() { struct B { x: u8 } }", "fn a() { struct B { x: u16 } }"), ["B"]);
  assert.deepEqual(why("#[derive(Component)] struct A;", "#[derive(Resource)] struct A;"), ["A"]);
});

test("a number that sizes a type counts as its shape, through others too", () => {
  const with_ = (n) => `const N: usize = ${n}; const M: usize = N * 2; struct A { x: [u8; M] }`;
  assert.deepEqual(why(with_(1), with_(2)), ["N"]);
});

test("a system's asks and what only starts the game need a reload, a static does not", () => {
  assert.deepEqual(why("static A: u8 = 1;", "static A: u16 = 2;"), [], "each patch has its own");
  assert.deepEqual(why("fn a(t: Res<Time>) {}", "fn a(t: Res<Time>, q: Query<&A>) {}"), ["a"]);
  assert.deepEqual(why("fn a(mut t: ResMut<Time>) {}", "fn a(mut time: ResMut<Time>) { 1 }"), [], "a name is no ask");
  assert.deepEqual(why("fn a(app: &mut App) {}", "fn a(app: &mut App) { app.add_systems(Update, b); }"), ["a"]);
  const start = (n) => `fn p(app: &mut App) { app.add_systems(Startup, (one, two.after(one))); } fn two() { ${n} }`;
  assert.deepEqual(why(start(1), start(2)), ["two"]);
});

test("the client's own source is understood", () => {
  const read = (file) => shape(readFileSync(path.join(repositoryRoot, file), "utf8"));
  const publish = [...read("crates/arena-client/src/publish.rs").values()].find(({ name }) => name === "publish");
  assert.ok(publish.system && !publish.start);
  const field = [...read("crates/arena-client/src/field_of_view.rs").values()];
  assert.ok(field.find(({ name }) => name.endsWith("::build")).start);
  assert.ok(!field.some(({ name }) => name.includes("tests")));
});

test("the compiler's first error is told with its place", () => {
  const diagnostic = {
    message: "mismatched types",
    level: "error",
    spans: [{ is_primary: true, file_name: "crates/a/src/b.rs", line_start: 7, label: "expected `u32`" }],
  };
  const whole = { message: `Build failed:\n   ${JSON.stringify(diagnostic)}\n   {"level":"error","spans":[],"message":"aborting"}` };
  const line = JSON.stringify(whole);
  assert.deepEqual(faults(["not json", line, line]), [
    { file: "crates/a/src/b.rs", line: 7, message: "mismatched types (expected `u32`)" },
  ]);
});

test("a slim module is the same without its notes, and as long as its memory", () => {
  const head = [0, 97, 115, 109, 1, 0, 0, 0];
  const note = [0, 5, 4, 110, 111, 116, 101]; // "note"
  assert.deepEqual([...slim(Buffer.from([...head, ...note]))], head);
  // dylink.0 asking for 200 bytes of memory.
  const link = [0, 15, 8, ...Buffer.from("dylink.0"), 1, 4, 200, 1, 0, 0];
  const made = slim(Buffer.from([...head, ...link]));
  assert.ok(made.length >= 200 && WebAssembly.validate(made));
});

test("a patch says where in the table its functions lie", () => {
  const head = [0, 97, 115, 109, 1, 0, 0, 0];
  // From the place given with it: the functions 2, 1 and 1, which has no one place.
  const table = [9, 9, 1, 0, 0x23, 0, 0x0b, 3, 2, 1, 1];
  const names = [0, 14, 4, ...Buffer.from("name"), 1, 7, 2, 1, 1, 97, 2, 1, 98];
  assert.deepEqual([...functions(Buffer.from([...head, ...table, ...names]))], [["b", 0]]);
});

test("dx is told of every crate the client is made of", () => {
  const text = readFileSync(path.join(repositoryRoot, "crates/arena-live-code/Cargo.toml"), "utf8");
  for (const crate of CRATES) if (crate !== "arena-live-code") assert.match(text, new RegExp(`^${crate} = `, "m"));
  const client = readFileSync(path.join(repositoryRoot, "crates/arena-client/Cargo.toml"), "utf8");
  for (const [, crate] of client.matchAll(/^(arena-[a-z]+) = /gm)) assert.ok(CRATES.includes(crate), crate);
});

test("the workspace is a copy with the repository's own versions", () => {
  const ws = mkdtempSync(path.join(tmpdir(), "live-code-"));
  try {
    const text = manifest(repositoryRoot);
    assert.match(text, /rust-version = /);
    assert.match(text, /unsafe_code = "deny"/);
    const own = readFileSync(path.join(repositoryRoot, "Cargo.lock"), "utf8").trim();
    assert.ok(lock(repositoryRoot).startsWith(own));
    assert.match(lock(repositoryRoot), /name = "subsecond"\nversion = "0\.7\.10"/);
    assert.ok(!own.includes('name = "subsecond"'), "the repository's lock knows nothing of it");
    fill(repositoryRoot, ws);
    const file = "crates/arena-client/src/lib.rs";
    assert.equal(carry(repositoryRoot, ws, file), false, "nothing to do for what is the same");
    const source = readFileSync(path.join(repositoryRoot, file), "utf8");
    assert.equal(carry(repositoryRoot, ws, file, 7), true, "dx is given it anyway");
    assert.equal(readFileSync(path.join(ws, file), "utf8"), `${source}\nconst _: u64 = 7;\n`);
    assert.equal(carry(repositoryRoot, ws, file), false, "the mark is no change");
    writeFileSync(path.join(ws, file), "");
    mkdirSync(path.join(ws, "crates/arena-sim/src/old"));
    writeFileSync(path.join(ws, "crates/arena-sim/src/old/gone.rs"), "");
    assert.equal(carry(repositoryRoot, ws, file), true);
    assert.equal(carry(repositoryRoot, ws, "crates/arena-sim/src/old/gone.rs"), true, "what is gone goes");
  } finally {
    rmSync(ws, { recursive: true });
  }
});

test("without the daemon the page is told there is none", async () => {
  const middleware = liveCodeMiddleware(path.join(tmpdir(), "no-such-socket"));
  const server = createServer((req, res) => middleware(req, res, () => res.end("next")));
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const { port } = server.address();
    assert.equal((await fetch(`http://127.0.0.1:${port}/__live-code/state`)).status, 404);
    assert.equal(await (await fetch(`http://127.0.0.1:${port}/other`)).text(), "next");
  } finally {
    server.close();
  }
});
