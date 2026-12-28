# Match protocol: news and browser telemetry

## News

The launcher page's news (`door/news.rs`): plain text, never rendered as
HTML.

- `GET /api/news`: `{news: [{id, title, body, posted, author?}]}`, newest
  first, at most 50; public, `Cache-Control: no-store`.
- `POST /api/admin/news` `{title, body}`: admins only (the role is checked
  on every request, as for the other admin tools; an allowed `Origin` is
  required). Text is cleaned (control and bidi-override characters dropped,
  line breaks kept in the body, trimmed); titles hold 1–80 characters and
  bodies 1–2000. 201 with the item, 422 `{error: "invalid_news", problem}`
  (`empty_title`, `long_title`, `empty_body`, `long_body`), 400 `bad_request` for a body over
  16 KiB or not of this shape, 401/403 as for admin tools.
- `DELETE /api/admin/news/<id>` (16 hexadecimal digits): 204, or 404.
- Posts and deletes share the door's per-address limit for login routes.
- `news.json` items that fail these checks (a hand-edited file) are dropped
  when the door starts; a file that cannot be read is set aside
  (`news.json.unreadable-<time>`) and logged, never overwritten.
- Kept in `news.json` in the `--news-dir` directory, written atomically (in
  memory without one); the oldest beyond 50 go.

## Browser telemetry

The game page reports a few scrubbed facts to the front door's
`POST /api/telemetry` ([ADR 0054](../decisions/0054-observability-logs-metrics-and-local-lgtm.md),
`web/src/domain/telemetry.ts`, `crates/arena-world/src/door/browser.rs`). Each
request is one JSON object tagged by `kind`, at most 2 KB, from an allowed
`Origin`, within a per-address rate limit. Unknown kinds or fields are refused
(422), and the door answers 204 with no body.

| `kind` | Fields besides `page` |
| --- | --- |
| `error`, `rejection`, `wasm_panic` | `message` |
| `webgl_context_lost` | none |
| `startup` | `first_state_ms`; once the arena is ready also `ready_ms`, `long_tasks`, `longest_task_ms`, `blocked_pct` (main-thread long tasks during loading; optional) |
| `match_summary` | `spectator`, `seconds`, `rtt_p95_ms`, `corrections`, `reconnects`, `hash_mismatches`, `underruns`, `tick_rate`, `frame_ms` |

Because unknown fields are refused, a door must be deployed before (or with)
a page that sends new fields: an older door answers 422 to the startup
report's loading figures (added 2026-12-14), and that report is lost.

`page` is the origin and path only. Both the page and the door remove URL
passwords (`//user:pass@`), any query or fragment, and any hex run of 16 or
more digits from text, so join tickets cannot travel. Both scrubbers are
tested against the shared cases in `tests/fixtures/scrub-cases.json`.

A page load sends at most 20 error reports, each distinct message once. It
also sends one summary per finished match, with a separate cap of 200. In
`match_summary`, `frame_ms` is the median of the engine's most recent frames
(up to 3600) when the match ends. A rejoin after the link has ended starts a
new summary.

Nothing is sent when the browser sends Do Not Track or Global Privacy
Control. `?telemetry=off` also turns reports off, and the choice is
remembered on that device until `?telemetry=on`.
