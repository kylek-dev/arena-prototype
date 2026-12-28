// The workspace the game is built in when it takes changed code while it runs
// (ADR 0216): copies of the crates the client is made of and of
// crates/arena-live-code, under target/live-code/ws. A copy, because the tool
// that builds patches then sees a change only when the daemon hands it over,
// and because it cannot patch a workspace with other crates over the client.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import path from "node:path";

export const CRATES = ["arena-client", "arena-map", "arena-palette", "arena-protocol", "arena-sim", "arena-live-code"];
/** What the world server is built from too. */
export const RULES = ["arena-map", "arena-protocol", "arena-sim"];
const EXTRA = "crates/arena-live-code/extra.lock";

const PROFILE = `
# Quick to compile and still playable; \`subsecond\` does nothing without
# debug assertions.
[profile.live]
inherits = "dev"
opt-level = "s"
lto = "off"
debug = false
codegen-units = 256
incremental = true
[profile.live.package."*"]
opt-level = 3
debug-assertions = false
[profile.live.package.subsecond]
debug-assertions = true
`;

/** The workspace's manifest: the repository's own package and lint tables. */
export function manifest(root) {
  const text = readFileSync(path.join(root, "Cargo.toml"), "utf8");
  const table = (name) => {
    const found = new RegExp(`^\\[${name.replaceAll(".", "\\.")}\\]\\n(?:(?!\\[).*\\n)*`, "m").exec(text);
    if (!found) throw new Error(`Cargo.toml has no [${name}]`);
    return found[0];
  };
  return `# Made by scripts/live-code/workspace.mjs.
[workspace]
resolver = "3"
members = ["crates/*"]

${table("workspace.package")}
# Handing a patch over is unsafe; only arena-live-code allows itself that.
${table("workspace.lints.rust").replace('"forbid"', '"deny"')}${PROFILE}`;
}

const entries = (lock) => lock.split(/\n(?=\[\[package\]\])/).slice(1).map((entry) => entry.trim());
const id = (entry) => /name = "(.*)"\nversion = "(.*)"/.exec(entry).slice(1).join(" ");

/** The repository's lock with the packages only this workspace has. */
export function lock(root) {
  const own = readFileSync(path.join(root, "Cargo.lock"), "utf8");
  const has = new Set(entries(own).map(id));
  const extra = entries(readFileSync(path.join(root, EXTRA), "utf8")).filter((entry) => !has.has(id(entry)));
  return `${[own.trim(), ...extra].join("\n\n")}\n`;
}

/** Writes down what `made`, a lock Cargo finished, has beyond the repository's. */
export function keepExtra(root, made) {
  const has = new Set(entries(readFileSync(path.join(root, "Cargo.lock"), "utf8")).map(id));
  const extra = entries(readFileSync(made, "utf8")).filter((entry) => entry.includes("\nsource = ") && !has.has(id(entry)));
  const head = "# The packages only the live-code workspace has, pinned; Cargo.lock has the rest.\n# Written by `scripts/live-code.sh --lock`.\n";
  writeFileSync(path.join(root, EXTRA), `${head}\n${extra.join("\n\n")}\n`);
  return extra.map(id);
}

function* files(folder) {
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const full = path.join(folder, entry.name);
    if (entry.isDirectory()) yield* files(full);
    // An editor's own files come and go.
    else if (entry.isFile() && !/^\.|~$|\.(?:sw.|tmp)$|^\d+$/.test(entry.name)) yield full;
  }
}

/** Path (from the repository's root) to size and time of every file of the crates. */
export function listing(root) {
  const found = new Map();
  for (const crate of CRATES) {
    for (const file of files(path.join(root, "crates", crate))) {
      try {
        const { size, mtimeMs } = statSync(file);
        found.set(path.relative(root, file), { size, mtimeMs });
      } catch {
        // Gone between the two.
      }
    }
  }
  return found;
}

/** Makes the workspace what the repository is now. Files that are the same
 * are left alone, so that Cargo builds only what changed. */
export function fill(root, ws) {
  mkdirSync(ws, { recursive: true });
  const put = (file, text) => {
    const to = path.join(ws, file);
    if (!existsSync(to) || readFileSync(to, "utf8") !== text) writeFileSync(to, text);
  };
  put("Cargo.toml", manifest(root));
  put("Cargo.lock", lock(root));
  put("rust-toolchain.toml", readFileSync(path.join(root, "rust-toolchain.toml"), "utf8"));
  for (const name of ["assets", "docs"]) {
    if (!existsSync(path.join(ws, name))) symlinkSync(path.join(root, name), path.join(ws, name));
  }
  const now = listing(root);
  for (const file of now.keys()) carry(root, ws, file);
  for (const crate of readdirSync(path.join(ws, "crates"))) {
    for (const file of files(path.join(ws, "crates", crate))) {
      if (!now.has(path.relative(ws, file))) rmSync(file);
    }
  }
  return now;
}

/** At the end of a file handed to dx, where it moves no line. dx compares a
 * file with what it last read of it, and reads only the first of several saved
 * at once: without something new in each, it misses changes. */
const MARK = "\nconst _: u64 = ";
const unmarked = (bytes) => {
  const at = bytes.lastIndexOf(MARK);
  return at >= 0 && /^\d+;\n$/.test(bytes.subarray(at + MARK.length).toString()) ? bytes.subarray(0, at) : bytes;
};

/** Copies one file, or takes it away where it is gone; true if it differed. */
export function carry(root, ws, file, mark) {
  const [from, to] = [path.join(root, file), path.join(ws, file)];
  if (!existsSync(from)) {
    const was = existsSync(to);
    rmSync(to, { force: true });
    return was;
  }
  const text = readFileSync(from);
  if (existsSync(to) && text.equals(unmarked(readFileSync(to)))) {
    if (!mark) return false;
  }
  mkdirSync(path.dirname(to), { recursive: true });
  writeFileSync(to, mark ? Buffer.concat([text, Buffer.from(`${MARK}${mark};\n`)]) : text);
  return true;
}
