# Developer setup from a fresh machine

This guide is for a developer cloning and modifying the project. Install the tools below once; Cargo and npm then download the pinned project dependencies. There is no separate Bevy/editor installation, database, asset download, or AI service requirement. The optional world server is built from this workspace (see below).

## Prerequisites

| Tool | Purpose |
| --- | --- |
| Git | Clone and contribute changes |
| Rust via rustup | Cargo, compiler, rustfmt and Clippy; rust-toolchain.toml selects Rust 1.99.1 |
| Platform C/C++ build tools | Linker and native build dependencies used by Rust tooling |
| Python 3 | Local static web server and GitHub export script |
| Node.js 24 with npm | Browser tests, JavaScript checks and npm scripts; matches CI |
| Current desktop browser with WebGL2 | Manual playtesting |

GitHub CLI (`gh`) is optional for gameplay development. It is used to manage/export GitHub Issues and Projects and synchronize the wiki; those tasks require authentication with the relevant repository/project permissions.

## Ubuntu / Windows with WSL

On a fresh Windows machine, open PowerShell as Administrator and run:

```powershell
wsl --install
```

Restart if requested, open Ubuntu, and complete its initial user setup. See [Microsoft's WSL installation guide](https://learn.microsoft.com/en-us/windows/wsl/install). Run the following Linux commands inside Ubuntu, not PowerShell.

For Ubuntu 24.04, install the base build tools and libraries:

```sh
sudo apt-get update
sudo apt-get install -y git curl ca-certificates build-essential pkg-config libssl-dev python3 libx11-dev libxkbcommon-dev
```

Install Rust using the [official rustup installer](https://rust-lang.org/tools/install/):

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

Install **Node.js 24 and npm** using the [official Node.js downloads/instructions](https://nodejs.org/en/download), selecting the Linux installation appropriate for your architecture. Under WSL, install Node inside Ubuntu as well. Open a new terminal if the installer changes PATH, then check:

```sh
git --version
rustup --version
python3 --version
node --version
npm --version
```

Node should report `v24.x`. Continue with the common project setup below.

## macOS

1. Run `xcode-select --install` in Terminal and finish installing Apple's command-line tools, which provide Git and the C/C++ toolchain.
2. Install Python 3 from [python.org](https://www.python.org/downloads/).
3. Install Node.js 24 with npm from [nodejs.org](https://nodejs.org/en/download).
4. Install Rust using the [official rustup installer](https://rust-lang.org/tools/install/):

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

Run the same version checks above, then continue below. The build scripts use Bash; macOS includes it. This guide uses WSL for Windows rather than mixing native Windows and Unix toolchains.

## Clone, install project dependencies, and verify

Run these commands in Bash on Linux/WSL or in a macOS terminal:

```sh
git clone https://github.com/kylek-dev/arena-prototype.git
cd arena-prototype

# The repository automatically selects and downloads its pinned Rust toolchain.
rustup show active-toolchain
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.122 --locked

# Install pinned frontend tools; no browser installation is required.
npm ci
npm test

# Native and JavaScript unit checks, WASM checks, then the browser build.
./scripts/check.sh
cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings
./scripts/build-web.sh

# Start the game for manual E2E review (see docs/BROWSER.md).
npm run serve
```

The first Rust build compiles dependencies and takes longer than subsequent work; generated output stays outside version control.

The optional PixelLabs reference character has a separate download and license; see [character setup](../assets/characters/README.md). It is not required to build or test a clean clone.

## Run and iterate

```sh
npm run serve
```

Open http://localhost:8000. Keep that terminal running; Ctrl+C stops the server. Open `/?debug=1` for read-only game state and diagnostics.

- Rust rules/client changes: rerun the relevant checks and `./scripts/build-web.sh`, then reload the browser.
- React/TypeScript/CSS changes: `npm run dev` for hot reload using the existing generated engine; no Rust rebuild. `npm run build` rebuilds production UI only.
- Frontend checks: `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm test`; write readable formatting with `npm run format`.
- Input/domain/DOM watch loop: `npm run test:watch`; dependency-free legacy input loop: `npm run test:input:watch`.
- Rules-only test loop: `cargo test -p arena-sim`.
- Scripted original headless example: `cargo run -p arena-headless`.
- Headless combat telemetry (deterministic zero-network Arena batches with duration, draw rate, LOS blocks, spell/interrupt counts, and `Arena::advance` tick compute time):
  `cargo run --release -p arena-headless -- --matches 20 --team-size 2 --json` (pass `--per-match` for individual match records and `--map assets/maps/colosseum.json` for custom layouts).
- Balance batch (class pairs bot vs bot, 1v1 and 2v2, seeds 1–4, one thread a core; per-class tables and win matrices, time to kill, damage, healing, mitigation, control, starvation; `--out` Markdown and `--csv` reports; [BALANCE.md](BALANCE.md)):
  `cargo run --release -p arena-headless --locked -- balance --brief --out balance.md` (every class from both sides, about 14 s), or `-- balance --classes nightblade,gladiator`.

### World server (no browser client yet)

The authoritative world server ([ADR 0044](decisions/0044-authoritative-match-server.md), [protocol](PROTOCOL.md)) runs locally without accounts:

```sh
cargo run -p arena-world -- --dev            # ws://127.0.0.1:8080/play
curl -X POST 'http://127.0.0.1:8080/dev/match?team_size=1'   # match id and one hex ticket per seat (the match starts when the first one connects)
curl -X POST 'http://127.0.0.1:8080/dev/match?team_size=1&map=drowned-cathedral'   # on a map players cannot get yet (assets/data/maps.json)
curl http://127.0.0.1:8080/metrics            # Prometheus text counters
```

`--dev` generates a random ticket key and enables `POST /dev/match`; it refuses non-loopback `--bind` addresses. Without `--dev`, set `ARENA_TICKET_KEY` to at least 32 bytes of hex shared with whatever issues tickets. `--debug-json` logs every message as JSON on stderr. With `--dev`, Ctrl+C stops at once (players receive `ServerShutdown`). Pass `--drain-seconds N` to drain instead: readiness (`/readyz`) fails, no new match starts, and running matches continue for up to N seconds (progress every 10 s). A second Ctrl+C or SIGTERM stops immediately. Without `--dev`, `--drain-seconds` is required; see ADR 0044 for choosing it. Without `--dev`, `--allow-origin URL` (the game page's origin, repeatable) or `--any-origin` is also required. Behind a reverse proxy, `--trusted-proxy CIDR` makes the per-address connection limit (`--connections-per-address`, default 12, unlimited with `--dev`) count players rather than the proxy. Server tests: `cargo test -p arena-world`.

To try queues and parties ([ADR 0046](decisions/0046-queues-parties-and-home-screen.md)), run `./scripts/dev-door.sh`, which starts a development world server and `arena-door` sharing a fresh key. Serve the client with `npm run serve` (which forwards `/api` to the door) and open http://localhost:8000. Then use Play online on the home screen, or in the game menu. To fill the other seats, queue bots: `cargo run -p arena-bot -- --queue 2v2 --door 127.0.0.1:8090 --bots 3 --seconds 900` (`1v1`, `2v2` or `3v3`; bots queue alone and accept every match). Accept the match in the window that appears ([ADR 0047](decisions/0047-accepting-matches-and-queue-status.md)). To test a party, open the invite link in a second browser profile or a private window, which gets its own guest id. The link lobby from [ADR 0045](decisions/0045-front-door-and-playtest-deployment.md) is still at http://127.0.0.1:8090/lobby/. To load the hub ([ADR 0056](decisions/0056-social-hub.md)), run `cargo run -p arena-bot -- --hub --door 127.0.0.1:8090 --bots 41 --seconds 30`: the bots join and wander, and the report gives bytes and states per bot per second, the largest view and the instances used (41 bots fill one instance and open a second; `--dev` doors allow 64 queue connections per address). To deploy for remote players, see [DEPLOYMENT.md](DEPLOYMENT.md).

To play a network match in the browser, start the server and the client, then create a match and open one printed link per seat, each in its own tab or browser:

```sh
cargo run -p arena-world -- --dev        # terminal 1
npm run serve                              # terminal 2 (after ./scripts/build-web.sh)
./scripts/dev-match.sh 1                   # team size 1–3; prints one join link per seat
```

The tab joins its seat, reconnects by itself after a dropped connection, and rejoins after a reload; a banner shows the connection state, and Menu → Leave match returns to practice (Rejoin match goes back). Add `?debug=1` before the `#` for network statistics in the diagnostics overlay. Tabs in one window work: a background tab keeps its seat while its rendering is paused. With `--dev` the server also prints each seat's input flow every 5 s (ticks, inputs received and applied per second, folds, starved ticks and queue range).

On WSL2, check the VM's clock: if `dmesg` reports "Adjusting tsc more than …%", the Linux monotonic clock (which the server ticks by) can run several percent off Windows' clock, so game time runs slow. Browsers cope, because clients follow the server's measured tick rate, but you can switch the clock source until the next WSL restart: `echo hyperv_clocksource_tsc_page | sudo tee /sys/devices/system/clocksource/clocksource0/current_clocksource`. The server prints one line per seat change (`match …: seat 1 joined`, `… taken over`, `… disconnected`), which shows which match and seat each tab holds. Join links carry the ticket in the URL fragment; the page removes it from the address bar. The match starts when every seat has joined.

Bot players exercise a running `--dev` server with simulated latency and report latency, consistency and recovery:

```sh
cargo run --release -p arena-bot -- --matches 1 --rtt 100 --jitter 20 --seconds 20
cargo run --release -p arena-bot -- --matches 167 --team-size 3 --seconds 30 --rtt 50 --jitter 10 --server-pid <server pid>
cargo run --release -p arena-bot -- --rtt 100 --reconnect-every 5 --seconds 20   # drop out and rejoin
```

`./scripts/server-smoke.sh` runs the same short (about 5 s) server-and-bots smoke test that CI runs (after `cargo build -p arena-world -p arena-bot`). Pass `--interp-delay-ms MS` (default `100`) to set a fixed remote view delay or `--adaptive-interp` to match the browser client's adaptive `InterpDelay` estimator ([ADR 0049](decisions/0049-bounded-targeting-lag-comp-and-adaptive-interp.md)), and `--server-pid PID` (Linux) to profile user/kernel/match-tick CPU, peak RSS, and context switches. `--json` prints the report as JSON, including deduplicated `outcomes` (wins and draw rate), `round_duration`, `combat` (LOS blocks, hits, damage, heals, casts, interrupts), `targeting_fairness` (range/LoS disagreement rates, lag-compensated saves, and distance errors), `bandwidth` (live 30 Hz full vs lossless delta and 20/15 Hz estimates), `server_metrics.tick_mean_microseconds`, and `server_profile`. The bot exits non-zero on any error, unexpected close, state hash mismatch or failed rejoin. See the [load baseline](research/match-server-load.md) and [2026-11-21 netcode measurements](research/netcode-measurements-2026-11-21.md).

## VS Code tasks

Open the repository folder in VS Code (on Windows, use **WSL: Open Folder in WSL**). The tasks in [`.vscode/tasks.json`](../.vscode/tasks.json) use the same tools and prerequisites as the commands above; they do not install Rust or the WASM tooling automatically.

- **Terminal → Run Build Task** (`Ctrl+Shift+B`): complete browser build, including Rust/WASM and frontend.
- **Tasks: Run Test Task**: frontend/input tests by default. Rules-only and dependency-free input tasks are also available.
- **Tasks: Run Task → Check: frontend**: types, lint, formatting and tests without compiling Rust.
- **Check: complete project**: native/frontend checks, WASM Clippy and a complete browser build, in sequence. This does not run a browser or establish rendered acceptance.
- **Dev: frontend hot reload** / **Dev: serve production build**: start a persistent server using an existing complete build. Use **Tasks: Terminate Task** to stop servers or the test watcher.
- Other tasks install npm dependencies, run the headless scenario, run individual checks, watch tests, or explicitly format frontend/Rust files.

Run **Setup: npm dependencies** once after cloning or when the lockfile changes, then **Build: complete browser client** before starting either server. Tasks do not run automatically when opening the folder; Playwright remains an explicitly manual diagnostic command.

### Debugging with F5

Select a configuration from **Run and Debug** in [`.vscode/launch.json`](../.vscode/launch.json):

- **Browser: frontend hot reload** starts Vite, waits for readiness, then launches Chrome with the read-only diagnostics panel enabled. Uses VS Code's built-in JavaScript debugger; install Chrome first. TypeScript/JavaScript breakpoints use Vite's development source maps.
- **Browser: production preview** serves the existing `dist/` build and opens Chrome. It does not rebuild; run the complete browser build after Rust changes or the frontend-only build after UI changes. Production source maps are not enabled, so use hot reload for source-level UI debugging.
- **Rust: headless scenario (CodeLLDB)** builds and debugs `arena-headless`. Install the **CodeLLDB** extension (`vadimcn.vscode-lldb`) in the workspace environment (inside WSL when applicable).

Browser launches require an existing complete browser build and do not debug Rust/WASM source. The servers use strict port 8000 to avoid silently debugging a different port; stop any other server on that port before switching configurations. Stopping the browser debugger may leave its server running; use **Tasks: Terminate Task** to stop it. Launching a browser is not a recorded manual acceptance pass.

See [browser development](BROWSER.md) for controls, optional Firefox coverage, pointer-lock automation, and how measurements are collected. Ubuntu native/JavaScript tests and WASM compile checks run in GitHub Actions; E2E validation is manual; fresh macOS and Windows/WSL installations have not been exhaustively rehearsed on pristine machines.
