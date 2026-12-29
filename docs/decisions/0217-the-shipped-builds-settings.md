# ADR 0217: The shipped build's settings, and a shorter client build on GitHub

Status: accepted by the user (2026-12-28), with the engines packed at build time. Follows the [compiler experiments](../research/2026-12-28-compiler-experiments.md), which measured one still scene on one machine. Changes [ADR 0211](0211-side-by-side-checks.md)'s client build.

## Decision

`[profile.web]` optimizes the dependencies (Bevy, wgpu and the rest) with `opt-level = 3` and one codegen unit each. Our own crates stay at `s` with 16 units.

| | before | now |
|---|---|---|
| Processor time a frame | | 9 to 26% less, by scene and machine; no clear change where the graphics card is the limit |
| Engine download, WebGPU / WebGL2 (as Caddy sends it) | 10.2 / 11.0 MB | 6.9 / 7.6 MB, packed at build time (10.5 / 11.4 MB without) |
| Build after an edit in the client (MacBook) | 32 s | 29 s |
| Build with nothing cached (MacBook, one engine) | 112 s | 155 s |

`[profile.quick]` no longer inherits from `web`, or it would take over the single units. Cargo's list of what it builds, and how, is the same as before for `quick`.

The shipping build packs both engines once, instead of Caddy on every request at its fast level: zstd at level 19, and Brotli for browsers without zstd (`scripts/pack-engine.mjs`, called by `scripts/build-web.sh`). Caddy sends the packed file as it does the textures' (`precompressed zstd br`).

| Download, WebGPU / WebGL2 | before | new settings | and packed |
|---|---|---|---|
| zstd | 10.2 / 11.0 MB | 10.5 / 11.4 MB | **6.9 / 7.6 MB** |
| Brotli | none, gzip instead: 11.2 / 12.0 MB | | 7.3 / 8.1 MB |

- **It adds 13 to 17 s to the shipping build** (four packings side by side, on the PC while it was busy), and 0.6 s to compare each packed file with its engine. Brotli stays at quality 9: 10 saves another 9% and takes 38 s for one engine instead of 4.
- **The quick build does not pack.** A packed file left from an earlier build would be sent in place of the newer engine, and the game would not start. So `scripts/build-engine.sh` deletes them before every build, and `scripts/check-static-assets.py` refuses a quick build that has one, or a shipped build that lacks one.
- A browser with neither gets gzip from Caddy on the fly, as before.
- **Tried with Caddy 2.11.9 and this Caddyfile:** each answer is byte for byte the packed file, as `application/wasm` with its `Content-Encoding` and `Vary: Accept-Encoding`, and an unchanged one is a 304. In Chrome, with both renderers, `instantiateStreaming` took the engine without falling back, and the loading bar rose in small steps to the engine's full share: it counts unpacked bytes, as `pkg/sizes.json` does.

GitHub keeps `browser-build` for 7 days instead of 90 (1.7 GB for each push). Releases and caches stay as they are.

## What was tried

MacBook M3 Pro, WebGPU, 1280×720, no frame limit, three rounds. Median processor time a frame, against today's settings in the same round. gzip as in the build's own output.

| Dependencies / our crates | gzip MB | hub | fight | after an edit |
|---|---|---|---|---|
| s / s, today | 10.5 | 9.1 ms | 6.5 ms | 32 s |
| the same, built twice (noise) | 10.5 | 0% | ±1.5% | |
| 3 / 3 | 12.7 | −12% | −14% | 34 s ¹ |
| 3 / s | 12.1 | −11% | −10% | 30 s ¹ |
| 3 for the 40 hot crates and ours, s for the rest | 12.3 | −15% | −12% | |
| real thin LTO, s | 10.4 | −10% | −9% | 65 s ¹ |
| real thin LTO, 3 | 13.5 | −12% | −14% | |
| **3 in one unit / s** | **10.9** | **−18%** | **−13%** | **29 s** |
| 3 in one unit / 3 | 11.7 | −17% | −17% | |
| 3 in one unit / 3 in one unit | 10.8 | −18% | −19% | 139 s |

¹ From the earlier experiments.

One unit for each dependency is what wins: the code is both faster and smaller than with 16, and it costs time only when the dependencies are compiled. Picking hot crates by hand gains nothing over taking all of them. The last row is up to 5 points better than the chosen one, for a client that takes 2 min 20 s to compile after every edit, on one thread; on GitHub, whose machines are slower, more.

Not tried: `opt-level = 2` (the earlier experiments found it as large as 3), fat LTO, wasm-opt (it made the download larger).

## Frames where they matter

Each pair is today → now, medians; the percentage is the median of the changes within each round. p50 is the usual frame, p95 the slow one in twenty. "Processor" is the time inside the browser's frame callback, on the page's thread. The hub was on a real server connection with 12 bots walking about; the fight was a 3v3 on a real server, five bots casting around the player; the still scene was the practice arena. 1920×1080 on the PC, 1280×720 on the MacBook; no frame limit except where marked. Today's settings ran twice in every round, so the last column shows how far apart two equal builds came out.

| | rounds | Processor p50, ms | Processor p95, ms | Frame p50, ms | Frame p95, ms | equal builds, p50 |
|---|---|---|---|---|---|---|
| **MacBook, WebGPU** | | | | | | |
| still | 3 | 3.9 → 2.9 (−26%) | 4.4 → 3.3 (−25%) | 4.1 → 3.1 (−25%) | 4.9 → 3.8 (−22%) | up to 3% |
| fight | 4 | 6.5 → 5.6 (−13%) | 7.6 → 6.5 (−15%) | 9.1 → 8.0 (−9%) | 12.1 → 11.1 (−9%) | up to 6% |
| hub, limited, 1080p | 3 | 8.6 → 7.6 (−12%) | 9.1 → 8.0 (−13%) | 18.4 → 18.3 (−1%) | 20.0 → 20.1 (−3%) | up to 4% |
| **MacBook, WebGL2** | | | | | | |
| still | 3 | 4.1 → 3.5 (−15%) | 4.7 → 4.0 (−14%) | 4.4 → 3.7 (−15%) | 5.2 → 4.5 (−14%) | up to 2% |
| fight | 3 | 7.4 → 6.7 (−9%) | 12.6 → 12.4 (−2%) | 10.1 → 9.5 (−5%) | 15.8 → 15.5 (−3%) | up to 1% |
| hub | 3 | 21.9 → 21.3 (−5%) | 66.8 → 64.2 (−4%) | 23.1 → 22.3 (−5%) | 69.4 → 66.8 (−4%) | up to 3% |
| **PC, RTX 3070 Ti, WebGPU** | | | | | | |
| still | 3 | 3.2 → 2.8 (−13%) | 3.6 → 3.2 (−12%) | 3.4 → 3.0 (−12%) | 4.0 → 3.6 (−11%) | 0% |
| fight | 5 | 5.0 → 4.6 (−9%) | 6.6 → 5.7 (−10%) | 7.2 → 6.8 (−6%) | 10.8 → 9.9 (−7%) | up to 22% |
| hub, limited | 3 | 5.6 → 4.7 (−15%) | 7.3 → 5.7 (−18%) | 8.2 → 7.8 (−7%) | 9.8 → 9.0 (−2%) | up to 6% |
| hub | 5 | 7.0 → 7.3 (−3%) | 9.6 → 9.3 (−2%) | 7.8 → 8.1 (−3%) | 10.6 → 10.2 (−2%) | up to 31% |
| **PC, WebGL2** | | | | | | |
| still | 3 | 2.8 → 2.4 (−14%) | 3.0 → 2.6 (−15%) | 2.9 → 2.5 (−15%) | 3.3 → 2.8 (−14%) | 0% |
| fight | 3 | 5.2 → 4.8 (−10%) | 6.7 → 6.1 (−8%) | 7.6 → 7.0 (−10%) | 10.7 → 10.1 (−8%) | up to 6% |
| hub | 3 | 6.8 → 6.3 (−9%) | 7.6 → 7.1 (−8%) | 7.6 → 7.2 (−8%) | 8.9 → 8.3 (−7%) | up to 4% |

What is noise, and what the numbers do not say:

- **The PC was in use by other work** (builds, renders waiting their turn). In one of its five fight rounds the new build came out 71% slower, and in two of the PC's hub rounds without a limit 6 and 11% slower; the still scene and the MacBook are the clean numbers.
- **The hub under WebGPU without a frame limit measures the graphics card**, not the build: the page's thread waits for the card inside the frame callback. Neither machine shows a gain there beyond noise (on the MacBook the median frame was 18% shorter, but the average did not move and the slow frames came out anywhere from 25 to 33 ms). With the browser's normal limit the thread does not wait, and both machines show 12 to 15% less work.
- **On the MacBook the hub is held up by the graphics card**, in both renderers. There the change saves battery and heat, not frames. Its WebGL2 hub shows no effect that can be told from noise.
- The PC's WebGL2 hub with the frame limit is not in the table: in two of five rounds the new build came out 56% slower while other work was running, in the other three 10 to 20% faster.
- Every fight goes a little differently, though the bots start from the same seed.

## Loading

A first visit to the hub on the MacBook, nothing cached, WebGPU, the network held to 50 Mbit/s and 25 ms, three times each; the engine as Caddy sends it. The runs of one build differ by 0.03 s up to the first frame and by 0.5 s for the hub.

| | engine | engine there | first state from the engine | loading screen done | in the hub |
|---|---|---|---|---|---|
| today | 10.2 MB | 2.48 s | 2.87 s | 21.0 s | 61.5 s |
| new settings, not packed | 10.5 MB | 2.51 s | 2.88 s | 21.0 s | 61.4 s |
| 3 / 3 | 12.2 MB | 2.79 s | 3.19 s | 21.3 s | 61.9 s |
| **now, packed with zstd 19** | **6.9 MB** | **1.94 s** | **2.32 s** | **20.5 s** | **60.9 s** |

Starting the downloaded engine takes 0.26 to 0.28 s with all of them. The art loaded on the way to the hub is **349 MB**: the engine is 3% of the first visit, and packed it takes half a second off it.

## GitHub

Times of PR #325, and of the push to main after it.

- **Why the `wasm` job took 4.4 min.** 149 s of it compressed all textures: of 401, 4 came from the cache, because there was no cache. Only the nightly run saved it, and none had run since it was added. 48 s uploaded `browser-build`, 37 of them (measured on the PC) zipping 1.7 GB of art that is mostly packed already.
- **Now** a full run of main saves the textures too when it found none, and `browser-build` is not zipped: 1.7 GB instead of 1.26.
- **Estimate**, not seen on GitHub: `wasm` 1.5 min instead of 4.4, the client build about 5.5 min instead of 8. The first pull request before a cache exists still compresses everything.
- **The checkout that hung for 30 minutes** stood in `git fetch` with no data coming. Git now gives up after 30 s below 1 kB/s (`GIT_HTTP_LOW_SPEED_*`, for every job of both workflows), and `actions/checkout` tries again by itself, three times in all; it passes these settings on to Git and repeats a failed fetch (read in its source). Tried here against a server that stops answering: Git ended after the set time, and without the setting it waited. Each checkout step also has a limit of 3 minutes; they take 6 to 24 s.
- **When the profile changes**, the caches do what they should: their key holds `Cargo.toml`. The pull request that changes it finds none and compiles everything on each push (the first such run took 15.5 min, the engines 5 and 7 min instead of 2). After the merge, main does not trust the pull request's proof, runs in full and saves new ones; the pull request after that is fast again.
