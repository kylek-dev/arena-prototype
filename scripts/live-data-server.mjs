// The part of the Vite dev server that hands the game its data files and
// shaders as they are saved, without a build (ADR 0210); never in a build.
//
//   GET /__live-data/files   {"<path>": "<text>"} of what the engine takes
//
// A saved one is sent to the open pages as the custom event "live-data:saved".
// What the rules are read from is named to the page too, but never sent: the
// server has its own copy, and only a build changes both.
import { existsSync, globSync } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import path from "node:path";
import { repositoryRoot } from "./map-editor-server.mjs";

/** What the engine takes; which at once and which as the page loads is the
 * engine's to say (`take` in crates/arena-client/src/live.rs). */
export const FILES = [
  "assets/data/{ambience,animation,culling,loading,proving,shadows,sounds,weapon_holds}.toml",
  "assets/data/visuals/**/*.toml",
  "assets/lighting.json",
  "assets/hub/{buildings,look,stations}.json",
  "assets/hub/models/models.json",
  "assets/arenas/*/scene.json",
  "crates/arena-client/src/**/*.wesl",
];
/** What needs a build, of what. */
export const BUILDS = {
  "the world server and the engine": [
    "assets/data/combat.toml",
    "assets/data/classes/*.toml",
    "assets/data/maps.json",
    "assets/hub/town.json",
    "assets/maps/*.json",
  ],
  // Written into Bevy's shader, and imported by others: no pipeline is told
  // to be theirs, so nothing could say what is wrong with one.
  "the engine": [
    "crates/arena-client/src/{character,lamp}_light.wesl",
    "crates/arena-client/src/weapon_glow/{carving,light}.wesl",
  ],
};
/** Taken by the page, which imports it, and then told to the engine. */
const LIGHTING = "assets/lighting.json";

/** The spells' looks: many files that the engine takes as one (ADR 0213). */
export const VISUALS = "assets/data/visuals";

/** The files of `VISUALS` as one text, each under a line with its path; the
 * engine's build does the same (spell_vfx/visual_files/join.rs). */
export async function visuals(root = repositoryRoot) {
  const found = globSync(`${VISUALS}/**/*.toml`, { cwd: root }).map((file) =>
    file.split(path.sep).join("/"),
  );
  const files = found.filter((file) => !/\/\./.test(file)).sort();
  const texts = await Promise.all(
    files.map((file) => readFile(path.join(root, file), "utf8")),
  );
  return files.map((file, k) => `#@ ${file}\n${texts[k]}\n`).join("");
}

const within = (patterns, file) =>
  patterns.some((pattern) => path.posix.matchesGlob(file, pattern));

/** What a saved file is to the game: a source to send whole (all the looks
 * when it is one of theirs), one that needs a build, or nothing. `file` is relative to the repository. */
export function changed(file) {
  const build = Object.keys(BUILDS).find((what) => within(BUILDS[what], file));
  if (build) return { needs: file, build };
  if (!within(FILES, file)) return undefined;
  return { source: file.startsWith(`${VISUALS}/`) ? VISUALS : file };
}

/** Calls `tell` with a file's text and how many ms ago it was saved, once it
 * is written: a big file comes in pieces, and some editors empty one first. */
export function whenWritten(tell) {
  const waiting = new Set();
  return async (file) => {
    if (waiting.has(file)) return;
    waiting.add(file);
    try {
      let now = await stat(file);
      for (
        let before;
        before?.mtimeMs !== now.mtimeMs || before.size !== now.size;
      ) {
        before = now;
        await new Promise((resolve) => setTimeout(resolve, 40));
        now = await stat(file);
      }
      const text = await readFile(file, "utf8");
      // What is saved from here on is told anew.
      waiting.delete(file);
      if (text !== "") await tell(file, text, Date.now() - now.mtimeMs);
    } catch {
      // Gone again: the next save tells.
    } finally {
      waiting.delete(file);
    }
  };
}

/** The text of a source: of a saved file `text`, but all the looks for one of
 * theirs. */
export const whole = (source, text, root) =>
  source === VISUALS ? visuals(root) : text;

/** Calls `tell` with a file once it is gone and no other took its place. */
export function whenGone(tell) {
  return (file) => setTimeout(() => existsSync(file) || tell(file), 200);
}

export function liveDataMiddleware(root = repositoryRoot) {
  return async (req, res, next) => {
    if (
      req.method !== "GET" ||
      (req.url ?? "").split("?")[0] !== "/__live-data/files"
    )
      return next();
    const found = globSync(FILES, { cwd: root }).map((file) =>
      file.split(path.sep).join("/"),
    );
    const files = found
      .filter(
        (file) => changed(file).source && changed(file).source !== VISUALS,
      )
      .sort();
    const texts = files.map(async (file) => [
      file,
      await readFile(path.join(root, file), "utf8"),
    ]);
    texts.push(visuals(root).then((text) => [VISUALS, text]));
    res.setHeader("Content-Type", "application/json");
    res.setHeader("Cache-Control", "no-store");
    res.end(JSON.stringify(Object.fromEntries(await Promise.all(texts))));
  };
}

export function liveDataServer(root = repositoryRoot) {
  const relative = (file) =>
    path.relative(root, file).split(path.sep).join("/");
  return {
    name: "arena-live-data",
    apply: "serve",
    // The page imports the preset; without this Vite would load it anew for
    // each number tried.
    hotUpdate({ file }) {
      if (relative(file) === LIGHTING) return [];
    },
    configureServer(server) {
      server.middlewares.use(liveDataMiddleware(root));
      // The folders, not the files: a save may put a new file in the old
      // one's place, and a watch on the old one ends there.
      const folders = new Set(
        globSync([...FILES, ...Object.values(BUILDS).flat()], {
          cwd: root,
        }).map((file) => path.dirname(file)),
      );
      server.watcher.add([...folders].map((folder) => path.join(root, folder)));
      const written = whenWritten(async (file, text, ago) => {
        const what = changed(relative(file));
        const data = what.needs
          ? what
          : { ...what, text: await whole(what.source, text, root), ago };
        server.ws.send({ type: "custom", event: "live-data:saved", data });
      });
      const saved = (file) => {
        if (changed(relative(file))) return written(file);
      };
      server.watcher.on("change", saved);
      server.watcher.on("add", saved);
      const gone = whenGone(async () => {
        const data = { source: VISUALS, text: await visuals(root), ago: 0 };
        server.ws.send({ type: "custom", event: "live-data:saved", data });
      });
      server.watcher.on("unlink", (file) => {
        if (changed(relative(file))?.source === VISUALS) gone(file);
      });
    },
  };
}
