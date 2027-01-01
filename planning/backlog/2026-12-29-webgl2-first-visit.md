# Backlog: a first visit in WebGL2 (2026-12-29)

Seen while measuring [ADR 0222](../../docs/decisions/0222-a-smaller-first-download.md). Not worked on.

- [ ] (Lane B) **In WebGL2 with a new browser profile, the page stands still while it loads and the player may end in practice, not in the hub.**
    - **Seen:** RTX 3070 Ti, headless Chrome on Windows, three runs with a new profile. The one that reached the hub took 63 s, with single tasks of up to 17 s on the page's thread. The other two (one with the build before ADR 0222, one after) never reached it: after the time limit of 200 s and 280 s the page showed the practice arena, with no message of a lost connection in the picture. WebGPU does not do this.
    - **To reproduce:** the shipping build (`scripts/build-web.sh`), a world server and a door. Open the page with `?renderer=webgl2&debug=1` in Chrome with an empty `--user-data-dir`, press **Enter the game** and wait. A second start with the same profile is much faster (16 to 27 s), so take a new profile for each try.
    - **Cause, a guess:** Chrome builds the driver's shaders for the first time on the page's thread, and the connection times out meanwhile. To check: a performance trace of a first start, and which side closes the connection.
    - **Cause, measured 2027-01-01 ([ADR 0234](../../docs/decisions/0234-a-load-that-does-not-stand-still.md)):** of a first visit of 68 s, 62 s were 53 waits in `getProgramParameter`, the longest 17 s: wgpu asks for each program's link status right after linking it. That visit did reach the hub; which side closes the connection is still open.
    - **Also seen once:** a click on **Practice in the arena** in WebGL2 was not taken within 5 s. Perhaps the same.
