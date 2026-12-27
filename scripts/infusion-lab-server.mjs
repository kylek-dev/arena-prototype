// The infusion lab's part of the Vite dev server (ADR 0206), only when
// scripts/infusion-lab.sh starts it (INFUSION_LAB=1); never in a build.
//
//   GET /__infusion-lab/setup     versions to compare, weapons, infusion names
//   GET /__infusion-lab/sources   {"<path>": "<text>"} of the looks and shaders
//   GET /assets/{weapons,textures,vfx}/…  the tracked files, fresh from assets/
//
// A saved source or picture is sent to the open pages as the custom event
// "infusion-lab:saved", so the engine takes it in without a build.
import { existsSync, readdirSync } from "node:fs";
import { readdir, readFile, stat } from "node:fs/promises";
import path from "node:path";
import { repositoryRoot } from "./map-editor-server.mjs";

const GLOWS = "crates/arena-client/src/weapon_glow";
export const SOURCES = [
  "assets/data/visuals.toml",
  `${GLOWS}.wesl`,
  "crates/arena-client/src/spell_vfx/fx.wesl",
  // Each infusion's own.
  ...readdirSync(path.join(repositoryRoot, GLOWS), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap(({ name }) => ["blade", "fringe", "air", "coil", "carved"].map((part) => `${GLOWS}/${name}/${part}.wesl`))
    // Only liquids have ropes, and only a few have cards or fill a carving.
    .filter((file) => !/\/(coil|air|carved)\.wesl$/.test(file) || existsSync(path.join(repositoryRoot, file))),
];
const TYPES = { ".png": "image/png", ".jpg": "image/jpeg", ".glb": "model/gltf-binary" };
const CATALOGUE = "crates/arena-world/src/economy/catalogue.json";

function send(res, status, body, type = "application/json") {
  res.statusCode = status;
  res.setHeader("Content-Type", type);
  res.setHeader("Cache-Control", "no-store");
  res.end(body);
}

/** Where the served path `/assets/…` is in the repository, or nothing for
 * what the lab does not serve. */
export function tracked(pathname) {
  const match = pathname.match(/^\/assets\/((?:weapons|textures|vfx)(?:\/[a-z0-9_-]+)*\/([a-z0-9_-]+)(\.[a-z]+))$/);
  if (!match || !TYPES[match[3]]) return undefined;
  // Weapons are built one to a folder (scripts/prepare_weapon.py).
  const file = match[1].startsWith("weapons/") ? `weapons/${match[2]}/${match[2]}${match[3]}` : match[1];
  return { file: `assets/${file}`, type: TYPES[match[3]] };
}

/** What a saved file is to the lab: a source to send whole, a served file to
 * load again, or nothing. `file` is relative to the repository. */
export function changed(file) {
  if (SOURCES.includes(file)) return { source: file };
  const asset = file.match(/^assets\/((?:textures\/infusions|vfx)\/[a-z0-9_-]+\.(?:png|glb))$/);
  return asset ? { asset: asset[1] } : undefined;
}

/** `Name=http://127.0.0.1:8021;…` as a list; anything but a local address is
 * refused. */
export function versions(text = "") {
  return text
    .split(";")
    .filter(Boolean)
    .map((entry) => {
      const at = entry.indexOf("=");
      const [name, url] = [entry.slice(0, at), entry.slice(at + 1)];
      if (at < 1 || !/^http:\/\/127\.0\.0\.1:\d+$/.test(url))
        throw new Error(`INFUSION_LAB_VERSIONS: "${entry}" is not Name=http://127.0.0.1:port`);
      return { name, url };
    });
}

async function setup(root, name, others) {
  const folders = await readdir(path.join(root, "assets/weapons"), { withFileTypes: true });
  const catalogue = JSON.parse(await readFile(path.join(root, CATALOGUE), "utf8"));
  const items = Object.values(catalogue).filter(Array.isArray).flat();
  return {
    name,
    versions: others,
    weapons: folders.filter((entry) => entry.isDirectory()).map((entry) => entry.name).sort(),
    infusions: items
      .filter((item) => item?.kind === "weapon_glow")
      .map(({ id, name: title, rarity }) => ({ id, name: title, rarity })),
  };
}

export function infusionLabMiddleware(root = repositoryRoot, name = "Today", others = []) {
  return async (req, res, next) => {
    if (req.method !== "GET") return next();
    const pathname = (req.url ?? "").split("?")[0];
    try {
      if (pathname === "/__infusion-lab/setup")
        return send(res, 200, JSON.stringify(await setup(root, name, others)));
      if (pathname === "/__infusion-lab/sources") {
        const here = SOURCES.filter((file) => existsSync(path.join(root, file)));
        const texts = here.map(async (file) => [file, await readFile(path.join(root, file), "utf8")]);
        return send(res, 200, JSON.stringify(Object.fromEntries(await Promise.all(texts))));
      }
      // The packed copy of an infusion's picture is the last build's.
      if (/^\/assets\/textures\/infusions\/.*\.ktx2$/.test(pathname)) return send(res, 404, "{}");
      const asset = tracked(pathname);
      if (asset) return send(res, 200, await readFile(path.join(root, asset.file)), asset.type);
    } catch (error) {
      if (error?.code !== "ENOENT") return send(res, 500, JSON.stringify({ error: String(error) }));
      return send(res, 404, "{}");
    }
    next();
  };
}

export function infusionLabServer(root = repositoryRoot, env = process.env) {
  return {
    name: "arena-infusion-lab",
    apply: "serve",
    configureServer(server) {
      if (env.INFUSION_LAB !== "1") return;
      const others = versions(env.INFUSION_LAB_VERSIONS);
      server.middlewares.use(infusionLabMiddleware(root, env.INFUSION_LAB_NAME || "Today", others));
      // The folders, not the files: Git and many editors save by putting a new
      // file in the old one's place, and a watch on the old one ends there.
      const folders = new Set([...SOURCES.map(path.dirname), "assets/textures/infusions", "assets/vfx"]);
      server.watcher.add([...folders].map((folder) => path.join(root, folder)));
      const waiting = new Set();
      const saved = async (file) => {
        const what = changed(path.relative(root, file).split(path.sep).join("/"));
        if (!what || waiting.has(file)) return;
        waiting.add(file);
        try {
          // A big file comes in pieces: until it has not changed for a moment.
          let now = await stat(file);
          for (let before; before?.mtimeMs !== now.mtimeMs || before.size !== now.size; ) {
            before = now;
            await new Promise((resolve) => setTimeout(resolve, 40));
            now = await stat(file);
          }
          const text = what.source ? await readFile(file, "utf8") : undefined;
          // Some editors empty a file before they write it.
          if (text === "") return;
          // How long ago it was saved: the page's clock may be another's.
          const ago = Date.now() - now.mtimeMs;
          server.ws.send({ type: "custom", event: "infusion-lab:saved", data: { ...what, text, ago } });
        } catch {
          // Gone again: the next save tells.
        } finally {
          waiting.delete(file);
        }
      };
      server.watcher.on("change", saved);
      server.watcher.on("add", saved);
    },
  };
}
