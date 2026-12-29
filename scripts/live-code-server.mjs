// The part of the Vite dev server that lets the page reach the game built to
// take changed code while it runs (ADR 0216); never in a build. The work is
// done by scripts/live-code/daemon.mjs, which may be started and stopped while
// this runs: without it every request is answered with 404, and the page
// loads the engine of web/public/pkg as ever.
import { request } from "node:http";
import path from "node:path";
import { repositoryRoot } from "./map-editor-server.mjs";

const PREFIX = "/__live-code/";

export function liveCodeMiddleware(socketPath) {
  return (req, res, next) => {
    if (req.method !== "GET" || !req.url?.startsWith(PREFIX)) return next();
    const none = () => {
      if (!res.headersSent) res.statusCode = 404;
      res.end();
    };
    const asked = request({ socketPath, path: req.url.slice(PREFIX.length - 1) }, (answer) => {
      res.writeHead(answer.statusCode ?? 502, answer.headers);
      answer.pipe(res);
      answer.on("error", none);
    });
    asked.on("error", none);
    res.on("close", () => asked.destroy());
    asked.end();
  };
}

export function liveCodeServer(root = repositoryRoot) {
  return {
    name: "arena-live-code",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use(liveCodeMiddleware(path.join(root, "target/live-code/socket")));
    },
  };
}
