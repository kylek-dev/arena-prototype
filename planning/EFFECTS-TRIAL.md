# Effects trial: work order for a second machine

Written 2026-12-25 for a session on a Mac (M3 Pro, 18 GB). The user approved a trial of three effects in our own engine, inspired by slashfx: a torn weapon swing, a blood spell and a lightning spell, shown beside today's versions. The plan follows below.

## Setting up the Mac

1. Follow the macOS part of [DEVELOPMENT.md](../docs/DEVELOPMENT.md).
2. The scripts expect GNU tools: `brew install bash flock coreutils gnu-sed ffmpeg uv`, and put gnu-sed's and coreutils' `gnubin` folders first on `PATH`. The system's Bash is 3.2, its `sed -i -E` fails in `scripts/build-web.sh`, and `scripts/with-lock.sh` needs `flock` and `timeout`. Its `--mem` cap needs systemd and is skipped with a warning.
3. None of this was tried on a Mac yet. If a script fails there, fix it so that it still works on Linux, in a commit of its own.
4. Game sounds are not in this repository, so the game is silent there. That is expected.
5. One heavy job at a time: 18 GB does not carry two builds.

## Rules for this work

- Branch `feat/effects-trial` from `feat/pass-2026-12-24`. Push only that branch, never `main`, and open no pull request without the user's word.
- Others are working on the hub (`hub*.rs`, `assets/hub`), on all interface texts (`web/src`) and on spell descriptions (`assets/data/classes`). Leave those alone. Yours: `crates/arena-client/src/spell_vfx`, the trial file of looks and the lab.
- Load the `spell-vfx` skill first. Taste: dark, gritty, cinematic; never clean, neon or anime. Weapon trails were just made shorter and thinner on purpose (ADR 0196).
- After every shader change open the page once in Chrome with `?renderer=webgpu`: browsers refuse shaders that native builds and tests accept.
- **Stop after the swing** (step 2 of the order of work) and show the user old and new side by side before the blood and the lightning.
- slashfx is at `github.com/KanghyuckMoon/slashfx`. Read it, run nothing from it, and keep its MIT notice with any ported code.

---

# Effects trial: slashfx's ideas in our own engine

Written 2026-12-25. Study and design only: nothing was built, run, filmed or measured for this plan. Costs marked _estimate_ are arithmetic or judgement, not measurements.
Sources: slashfx (`github.com/KanghyuckMoon/slashfx`, MIT, `src/layers/...` below is its code) and this repository at 9591880f (`crates/arena-client/src/...`; `fx.rs`, `fx.wesl`, `fx_data.rs`, `wake.rs`, `blades.rs` live in `spell_vfx/`).

## In short

|           | Today                                                                    | Trial                                                                              |
| --------- | ------------------------------------------------------------------------ | ---------------------------------------------------------------------------------- |
| Lightning | **Pulse** (Test class): five even blue strands                           | one jagged main channel with forks, dark under-stroke, short crawl over the target |
| Blood     | **Bursting Vessels** (Bloodbinder): 16 sprite and particle emitters      | three to five torn sheets of blood thrown out of the body, breaking into drops     |
| Swing     | **Nightblade auto attack**: three trails, up to 1.4 m wide, up to 0.34 s | one torn strip and one steel hair, about 0.5 m wide, gone in 0.15 s                |

New engine parts: **a forking bolt** (`kind = "bolt"`) and **a tearing sheet** (`paint = "torn"`, on blade wakes and on a new `kind = "sheet"`). No new vertex layout, texture, draw call or render pass.

**No playable class has a lightning spell.** Pulse is the only one in the class data, and its class is `custom_only`, so players meet it only in custom matches. The trial proves the bolt; players would first see it widely through the Thunder Vein infusion, if the user likes it. The user refused lightning for the Riftcaller, so it must not go there.

## 1. How slashfx gets its look

It is an offline CPU renderer that spends seconds on a picture. The shapes and timing carry over; its per-pixel noise and screen passes do not. Lengths are in blade lengths (L), times in seconds, `smooth` is smoothstep, `sat` clamps to 0..1.

| Technique                                      | Formula or constants worth keeping                                                                                                                               | Where                                                  |
| ---------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Clock                                          | swing 0.34, life 1.10. Head `u = mix(x, smoothstep(x), .7)`. `pass(u)` is when the blade passed `u`; all ageing counts from it                                   | `path.rs:41-43, 227-243`                               |
| Stroke profile: pointed tail, neck, heavy head | `smooth(0,.22,u) * (.6+.4*smooth(.5,.85,u)) * (1-.30*exp(-((u-.45)/.14)^2))`                                                                                     | `layers/mod.rs:55-70`                                  |
| Always slender                                 | width scaled by `x/(1+x^4)^(1/4)`, `x = arc/3.3`: a short path makes a thin stroke, not a stubby one                                                             | same                                                   |
| Breakup from tail to head                      | `death = .34 + .40u + .07h`; `d = sat((t-death)/.40)`                                                                                                            | `mod.rs:36-38`, `element.rs:187`                       |
| Tear, never fade                               | `tear = .30a+.52b+.18n`; threshold `.18+.82d`; hole edge `smooth(-.03,.02,tear-thr)`; bright rim over the next .07                                               | `body.rs:184-188`                                      |
| Streaks                                        | noise stretched along the path: a (7 along, 17 across), b (13, 46), hair (17, 95), slightly warped. About 9:1, 12:1 and 19:1 in metres                           | `body.rs:172-177`                                      |
| Contrast in the sheet                          | dark inner part, a hard step at 43% of the width, bright lines only in the outer half, pale lip at 78-92%. One bright place (front third and lip); the rest ×.62 | `body.rs:215-275, 332-341`                             |
| Forked lightning                               | next list                                                                                                                                                        | `bolt.rs`                                              |
| Liquid                                         | sheet, then necked tubes, clots and drops. Drop size `.0025+.008q^3`: few large, many small. Spray clots where noise > .38                                       | `claws.rs:42-49, 110, 269, 300`                        |
| Liquid flight                                  | drag `s = (1-e^(-k*age))/k`, k 2.2-3.6                                                                                                                           | `mod.rs:40-53`                                         |
| Liquid light                                   | smooths a screen depth of the drops and takes normals from it                                                                                                    | `fluid.rs`                                             |
| Facets                                         | uneven quads (neighbours about 2:1), 24% deep ones, shatter from the tail, 45% vanish at once                                                                    | `body.rs:17-70`                                        |
| Fire body                                      | temperature first, one colour ramp after; cools with age; each border burns out raggedly; smoke lit from below                                                   | `fire.rs:9-28, 96-141`                                 |
| Hit                                            | largest in its first frames: flash `e^(-22a)`, streak along the cut, uneven spikes                                                                               | `burst.rs:54-99`                                       |
| Contrast rules                                 | covering matter first, light on top; one dominant stroke, few companions; clusters, not even spacing; the stage dims behind energy                               | `render.rs:46`, `element.rs:142,177`, `pieces.rs:6-13` |

The bolt, in full, because it is the best part:

- **Kink:** straight pieces between random corners, "smooth noise would bend like a cable" (`bolt.rs:8-13`). `course(x) = kink(x) + .45*kink(2.7x+.3) + .20*kink(7.1x+.7)`.
- **Strike** (20-46): two sideways offsets, `course(5x)` and `.6*course(5x)`; both ends pinned by `min(6x,1)*min(3(1-x),1)`; width `.18+.82(1-x)^.6`; light `.25+.75(1-x)^.6`.
- **Forks:** root at 15-80% of the parent, turned .35-.90 rad, 22-55% of its length, half its width, 62% of its light, two fewer forks of their own.
- **Re-strike:** the shape holds for .034 s, then jumps. Brightness `(.55+.75*hash)*(1-.35*since)`.
- **Line profile** (`mesh.rs:58-75`): core `exp(-.9x^2)`, halo `.16*exp(-x^2/4)`, a dark copy underneath `exp(-x^2/7)`. Never thinner than about 1.2 px: it widens and dims by the square root instead.
- **At the hit:** trunks to the floor keep their course while their corners jump (51-63); about five short arcs crawl over the target (149-157).

**Not for us:** the pink-and-foam blood and violet lightning of the test picture, full-screen dimming, lens-star spikes, the liquid screen pass, thousands of drops.

## 2. What our renderer has, and what is missing

Per frame, on the CPU (the page's one thread): `fx.rs` moves particles, sorts elements and writes world-space vertices (80 bytes each) into one reused mesh, drawn once. On the GPU: `fx.wesl` reads one noise texel and one sprite texel (two for a flipbook), dissolves, and writes premultiplied colour. WebGPU and WebGL2 run the same code, except warps, which are faint light on WebGL2. No storage buffers or compute, so neither new part may need them.

| Technique                 | We have                                       | Missing                                                                       |
| ------------------------- | --------------------------------------------- | ----------------------------------------------------------------------------- |
| Stroke profile            | width curve over age, pointed `tip`           | profile along the path                                                        |
| Tail-to-head breakup      | `tail_dissolve` on ribbons; wakes age per row | `tail_dissolve` on wakes                                                      |
| Tearing with a bright rim | noise dissolve with a glowing edge            | streaks: our noise is round, so holes look like moth holes                    |
| Dark inside, bright lip   | separate layered ribbons                      | one strip that does both                                                      |
| Forked bolt               | `lightning.rs`, for Pulse only                | one main channel, uneven forks, covering, palette colours, use by other looks |
| Kinked line in any look   | ribbon `wobble`, a sum of sines               | corners: today it bends like a cable                                          |
| Thrown sheet              | none                                          | all of it                                                                     |
| Drops                     | particles with gravity, drag, stretch         | a few-large, many-small size law                                              |
| Wet normals               | none                                          | skipped: needs scene depth, which our WebGL2 path lacks with MSAA (ADR 0130)  |
| Facets                    | `facet`, `crumble`                            | nothing needed now                                                            |
| Fire                      | flipbook sheets                               | nothing needed now                                                            |
| Light, shake, hit pause   | six pooled lights, `shake`, `hit_pause_ms`    | nothing                                                                       |

`lightning.rs` draws up to about 1,560 vertices a bolt (five strands of 33 points, three across, core and glow, plus twigs), allocates its lists every frame, and uses a separate additive mesh. Additive light washes out over our pale floor.

## 3. The three effects

Palette swatches only. The floor is pale daylight, so dark paint and `cover` give the contrast, not more brightness. None of the three repeats the team colour: rings and nameplates show that.

### 3.1 Lightning: Pulse

`assets/data/classes/test.toml:81`. Instant, no travel, 6 m, 1 s cooldown, 1,500 damage. **Why:** it is the only lightning, and its fan of equal strands is what `bolt.rs` improves most.

**Look:** a crack in the air. One broken white-grey channel, a few thin forks that die in the air, a dark bruise along it. Cold steel blue only at the edges.

| ms after the hit | Beat                                                                                                      |
| ---------------- | --------------------------------------------------------------------------------------------------------- |
| 0                | the rules have already hit: the whole channel is there on frame one; hand spark; small light at the chest |
| 0-34             | first shape, brightest, white core for at most two frames                                                 |
| 34-136           | three more shapes, each dimmer; the ends stay, the corners jump                                           |
| 60-240           | three to five short arcs crawl over the torso; two runs to the floor                                      |
| 136-240          | only the thin channel and dark stroke remain, in broken lengths                                           |
| 240-350          | a few falling grit sparks and a wisp of soot                                                              |

| Layer                | Geometry                                                       | Colour                                               |
| -------------------- | -------------------------------------------------------------- | ---------------------------------------------------- |
| `pu-channel`         | bolt, hand to chest, 24 segments, 4 forks with 1 sub-fork each | core `night-12`, edge `sky-4`, dark stroke `night-1` |
| `pu-thin`            | bolt, 2 loose strands, no forks                                | `sky-4`, dim                                         |
| `pu-crawl`           | 5 short bolts round the chest                                  | `night-12`, `sky-3`                                  |
| `pu-ground`          | 2-3 bolts, chest to floor, 2 forks each                        | the same, dimmer                                     |
| `pu-grit`, `pu-soot` | existing particles                                             | `night-11`, `night-2` paint                          |
| `pu-light`           | existing light, 0.1 s                                          | `sky-7`                                              |

- **Shader:** the line profile only: core, halo and dark stroke across one strip. No sprite.
- **From the game camera:** the pixel floor keeps forks from shimmering. One channel at least twice as bright as the rest gives the direction from caster to target. The face stays clear of the crawl.
- **Infusion:** none; it is not a weapon swing.
- **Flicker:** the shape jumps at 29 Hz, but brightness only falls after the first frame. Flashing at that rate is a seizure risk and also looks cheap.
- **Sound:** Pulse has no entry in `sounds.toml`. The trial films are silent; if accepted, one dry crack with grit on the hit.

### 3.2 Blood: Bursting Vessels

`assets/data/classes/bloodbinder.toml:367`. Instant, 30 m, no travel, 12 s cooldown, 3,600 damage, then 300 a second for 6 s. **Why:** "burst the veins" is the kit's most violent blood moment, and today it is sprites and flecks with no connected liquid. The 12 s cooldown also allows a large picture. Opened Artery is a heal and Vein Hook is small and constant, so both gain less.

**Look:** heavy dark blood torn out of the body, away from the caster. Each spurt is a connected sheet for a blink, then streaks open into holes, the strips part, and drops fall. Nearly black inside, wet crimson along one lip. Never pink, no foam, no glow.

| ms              | Beat                                                                                            |
| --------------- | ----------------------------------------------------------------------------------------------- |
| 0-70            | unchanged: hand clenches, thread snaps taut, veins show dark                                    |
| 70-100          | white heart (existing `bv-flash`), hit pause 60 ms, shake .2                                    |
| 80-200          | 5 sheets leave the chest one after another over 60 ms, uneven: one large, two medium, two small |
| 160-420         | they tear from their oldest end while they arc over and fall                                    |
| 200-700         | drops: few large, many small, in clots                                                          |
| 200-2800        | existing floor stains, then existing bleeding                                                   |
| each bleed tick | one small sheet, at the existing half scale                                                     |

**Emitters.** The impact is at its cap of 16, so this replaces instead of adding:

- `bv-sheet` (new) takes the slot of `bv-jets`.
- `bv-spray` goes: the sheet's own breakup covers it. `bv-exit` and `bv-gouts` get `size_power = 3` and fewer, larger drops.
- Everything else stays, so before and after differ only in the liquid.

**Geometry:** each sheet is what a swung hose throws. Row `k` left the chest `k*dt` seconds after the first, in a slightly turned direction, and has flown freely since. The curve, stretching and falling follow from that, with no simulation. 16 segments by 4 lanes.
**Colour:** `obsidian-1` and `ember-1` inside, `ember-2` body, `ember-3` lip; `obsidian-12` only as a thin glint for the first two frames.
**Shader:** torn paint with streaks, dark inside, lip, narrow rim. All alpha paint.
**From the game camera:** the sheets fly away from the caster, so the direction of the blow reads. They reach about 1.5 m and leave the target's outline by 0.45 s.
**Infusion:** none. **Sound:** no Bloodbinder spell has a sound yet. If accepted: a wet tear at 80 ms and a patter from 250 ms, made later with the class's sounds.

### 3.3 Swing: the Nightblade's auto attack

`[fx.nightblade-blades]`, `visuals.toml:11365`. One swing a second, blow at 367 ms, the blade cuts from 270 to 380 ms. **Why:** it already draws from the real path of the blade, so the comparison tests the paint and not the animation, and it is seen more often than any spell. The Gladiator's flat arc would gain more, but `swing_clips()` holds only dagger cuts, so its blade gives no path to draw from. It needs its own animation work first and is the natural next user.

**Look:** a short rag of darkness dragged by steel. Sharp at the front, torn into long shreds at the back, gone before the arm has settled. No violet mist.

| ms of the clip | Beat                                                                                            |
| -------------- | ----------------------------------------------------------------------------------------------- |
| 270            | strip begins as a point, no glow                                                                |
| 270-367        | widens toward the head; steel hair on the tip's line                                            |
| 367            | blow: existing white cut, dark cut and five sparks; 60 ms hit pause; the strip hangs in the air |
| 367-440        | tears from tail to head                                                                         |
| by 530         | nothing left (plus the 60 ms pause when it lands)                                               |

- **Layers:** `nb-wake` as torn paint, life .15 s (from .34), width .45-.60 m (from 1.3-1.4). `nb-wake-edge`: life .09 s, width .08 m. `nb-wake-veil` is removed.
- **Geometry:** the existing wake strip, up to about 81 rows by 7. With the profile and `tail_dissolve`.
- **Colour:** `obsidian-1` body, `arcane-2` only in the rim (today `arcane-4`), steel `night-11` to `night-12`.
- **From the game camera:** at .5 m it stays close to the arm and never crosses the target's nameplate. If it is too faint, the steel hair gets wider before the dark strip gets longer.
- **Infusion:** its own trail is still drawn over this in the infusion's colour. Film both, because a dark strip under a bright trail may be enough by itself. The approved infusion trails are not touched.
- **Sound:** unchanged (`swings.nightblade.hit`, the slices the user picked). They fit a shorter trail.

## 4. The smallest set of new engine parts

### Part A: a forking bolt

A new `Kind::Bolt` beside `Kind::Ribbon` in `fx.rs::element`, along the same moment's line.

```toml
[emitters.pu-channel]
kind = "bolt"
pin = true
life = [0.24, 0.24]
size = [0.10, 0.07, 0.03]    # whole strip, dark stroke included, metres
core = 0.16                  # share of it that is the white core
strands = 1                  # 1..6
corners = 5                  # large bends along the line, 2..12
kink = 0.07                  # sideways, as a share of the length, 0..0.3
forks = 4                    # 0..6; each has at most forks - 2 of its own (cap 1)
hold_ms = 34                 # a new shape this often; 0 never
shade = 0.7                  # the dark stroke under it, 0..1
color = ["sky-4", "sky-2"]
hot = "night-12"
brightness = [4.0, 1.6, 0.0]
cover = 0.5
dissolve = [0.0, 0.1, 0.9]   # gaps open along it
# Instead of the moment's line (crawl, ground):
# to = "around" | "floor", with radius = 0.35
```

```rust
/// Straight pieces between random corners: smooth noise bends like a cable.
fn kink(x: f32, seed: u32) -> f32 {
    let n = x.floor();
    let at = |k: f32| unit(hash(seed, k as i32 as u32)) * 2.0 - 1.0;
    at(n) + (at(n + 1.0) - at(n)) * (x - n)
}

fn bolt(out: &mut FxGeometry, e: &Emitter, d: &Draw, view: &View) {
    let shape = hash(d.seed, (d.clock / e.hold) as u32); // hold 0: always 0
    let look = look(e, /* as ribbon() does */);
    let mut stack = [Strike::default(); 16];             // fixed, no allocation
    // strands first, then forks, then their forks; the oldest is never dropped
    while let Some(s) = pop(&mut stack) {
        let (a, b) = s.way.any_orthonormal_pair();       // from the held line, so it cannot spin
        for k in 0..=s.segments {                        // 24, forks 10, sub-forks 6
            let x = k as f32 / s.segments as f32;
            let pinned = (6.0 * x).min(1.0) * if s.free { 1.0 } else { (3.0 * (1.0 - x)).min(1.0) };
            let away = (a * course(e.corners * x, s.seed)
                      + b * course(e.corners * x, s.seed + 5) * 0.6) * e.kink * s.long * pinned;
            let wide = s.width * (0.18 + 0.82 * (1.0 - x).powf(0.6));
            // never under 1.2 px: wider, and dimmer by the root
            let floor = 1.2 * view.pixel * (s.at(x) - view.eye).length();
            let dim = (wide / wide.max(floor)).sqrt();
            two_vertices(out, s.at(x) + away, wide.max(floor), dim, &look);
        }
        push_forks(&mut stack, &s, shape);
    }
}
```

- `View` gets one number, `pixel`: metres per pixel at 1 m.
- A strand that lands on something keeps more of its width than the formula gives (at least .5 at the far end), or the hit looks weak.
- When the trial is accepted, Pulse and later looks use this, and `lightning.rs` with its mesh and exemption from the palette (ADR 0042) can go. During the trial both stay.
- Later users: Thunder Vein's strike (`gw-arc-bolt`, a sine ribbon today), cracks of rift light, chain spells.

### Part B: a tearing sheet

**One paint, two sources of rows.** `paint = "torn"` works on ribbons, wakes and the new sheet.

```toml
[emitters.nb-wake]
kind = "ribbon"              # a wake, as today
paint = "torn"
streaks = 1.0                # finer above 1, 0.25..4
lip = 0.35                   # how strong the bright edge is, 0..1
profile = 1.0                # 0 even width, 1 pointed tail, neck, heavy head
tail_dissolve = 0.8          # now also read by wakes
blend = "alpha"
life = [0.15, 0.15]
size = [0.45, 0.60, 0.50]
color = ["obsidian-1"]
hot = "arcane-2"
dissolve = [0.0, 0.25, 1.0]

[emitters.bv-sheet]
kind = "sheet"
paint = "torn"
sheets = 5                   # 1..8, sizes by the cube law
spread_ms = 60               # the time one sheet takes to leave
swing = 50.0                 # degrees its direction turns meanwhile
direction = "forward"        # with cone, speed, drag, gravity as particles have
```

```rust
/// Row `k` of a thrown sheet: what left the mouth `k` steps after the first.
fn row(e: &Emitter, d: &Draw, s: &Throw, k: f32) -> Option<(Vec3, f32)> {
    let age = d.age - s.late - k * e.spread;
    if age <= 0.0 { return None; }                       // has not left yet
    let v = turned(s.way, s.axis, e.swing * (k - 0.5)) * s.speed;
    let go = (1.0 - (-e.drag * age).exp()) / e.drag;     // drag 0: go = age
    let fall = e.gravity * (age - go) / e.drag;          // drag 0: g*age^2/2
    Some((d.at + v * go - Vec3::Y * fall, age))
}
```

Both sources end in one function, `strip(out, rows, lanes, look, paint)`, taken out of `wake.rs`.

**Shader.** `sheet` is `u8 x 4` and only its first byte matters for a plain layer (0 means "not a flipbook"). The other three are free then: `[0, mode, a, b]`, mode 0 as today, 1 bolt, 2 torn. `flat` interpolation is already on. Non-flipbook looks must write zeros there, which a test should hold.

```wgsl
// Gradients are taken before the branch, as the file already does.
if mode == 2u {
    let along = in.noise_uv.x; let v = in.uv.y;          // 0 the lip, 1 the inside
    let a = noise_at(vec2(along * 0.5, v * 1.0)).r;
    let b = noise_at(vec2(along * 1.0, v * 3.0)).b;
    let tear = 0.36 * a + 0.64 * b;                      // plus a ragged border from v
    let gap = tear - mix(0.12, 1.0, dissolve);
    let keep = smoothstep(-0.03, 0.02, gap);
    let rim = (1.0 - smoothstep(0.0, 0.07, gap)) * keep;
    let outer = 1.0 - smoothstep(0.41, 0.45, v);         // the hard step
    let lip = smoothstep(0.02, 0.08, v) * (1.0 - smoothstep(0.18, 0.24, v));
    body = body * mix(0.35, 1.0, outer * b) + hot * (lip * lip_amount + rim * edge);
}
if mode == 1u {
    let x = abs(2.0 * v - 1.0) / core_share;
    let light = exp(-0.9 * x * x) + 0.16 * exp(-0.25 * x * x);
    let dark = shade * exp(-x * x / 7.0);                // coverage without colour
}
```

The noise scales above are starting values; the aim is streaks 9 to 12 times longer than wide **in metres**, set with the strip's width. The rim is narrow and dark for blood and swings; a bright rim is what makes slashfx look like anime.

### Part C: one field

`size_power` (1 by default, 1 to 7) on particles: size jitter by `q^power`, so few drops are large. One line in the emission code.

### Costs

All _estimates_, from the counts above.

|                                   | Vertices today          | Vertices in the trial                                                  | Overdraw                                  |
| --------------------------------- | ----------------------- | ---------------------------------------------------------------------- | ----------------------------------------- |
| One Pulse                         | up to 1,560             | about 600: channel 190, thin 100, crawl 90, ground 140, rest particles | thin strips                               |
| One Bursting Vessels, liquid only | about 150 (jets, spray) | 425, plus fewer particles                                              | 5 strips, at most 2-3 deep, about 0.3 s   |
| One Nightblade swing              | up to 1,700 (3 strips)  | up to 1,130 (2 strips)                                                 | less: a third of the width, half the life |

**Six players fighting**, the worst case of all six in one frame: six swings 6,800, six sheets 2,550, six Pulses 3,600: about 13,000 vertices or 1 MB written. Six such swings today are about 10,200 alone.

What was measured before: 14,352 vertices cost 0.17 ms natively (ADR 0130), and a full six-player spell rotation 0.31 ms mean and 0.46 ms worst on the GPU for sprites at 1080p on an RTX 3070 Ti (ADR 0132). Neither was measured in a browser.

| Budget for the trial's parts, six players | CPU, native | CPU, web page                     | GPU, 1080p |
| ----------------------------------------- | ----------- | --------------------------------- | ---------- |
| Target                                    | 0.15 ms     | 0.4 ms (assumes 2-3 times native) | +0.15 ms   |
| Stop and simplify at                      | 0.3 ms      | 0.8 ms                            | +0.3 ms    |

The torn paint costs two more texture reads a pixel, only where it draws. If over budget: 4 lanes in place of 7, then one streak read in place of two. Caps: bolts and sheets count toward the existing 96 meshes and ribbons a frame; a bolt draws at most 16 strikes.

## 5. Order of work

1. **Before films** of all three from today's branch, same seed and cameras. First, so nothing can be tuned to them.
2. **Torn paint and the swing.** Smallest change, seen most often. Show it to the user before going on: if they dislike the torn look, the blood sheet needs rethinking too.
3. **The bolt and Pulse.**
4. **The thrown sheet, `size_power` and Bursting Vessels.**
5. `--bench`, then one real browser run on WebGPU and one on WebGL2.
6. User's verdict per effect. Then an ADR, `docs/` updates, and removal of the losing version.

Old and new live side by side in a trial file read through `ARENA_VISUALS`, so the shipped looks stay until the verdict. New engine fields default to today's behaviour.

**Tests**

- Existing looks write the same vertices as before, byte for byte.
- A bolt: same seed, same shape; both ends within 1 cm of their targets; no strip under 1.2 px; the shape changes only at `hold_ms`; never more than 16 strikes.
- A wake with `tail_dissolve`: its oldest row is always at least as dissolved as its newest; nothing drawn after `life`.
- A sheet: no row before it has left; rows match the closed-form flight; same picture at 30 and 144 frames a second; drag 0 works.
- `check_emitter` refuses each new field out of range or on the wrong kind.
- No buffer growth in steady play; hidden units draw none of it; `cost_at_the_caps` with bolts and sheets added.

**Filming** (after the build, in the GPU lane, never while the user plays):

- `scripts/vfx/film_looks.sh lightning:game,impact,close bursting-vessels:game,impact,close`, then again with `ARENA_VISUALS=<trial file>`.
- `cargo run -p arena-proclab -- --vfx-lab nightblade --fight --female --film DIR`, bare blade and with an infusion.
- Show the two versions side by side, unlabelled and in random order, at full speed and quarter speed. The game camera decides; the close one only finds faults.
- Useful numbers from slashfx's own check (`render.rs:116-133`): share of white pixels, whether brightness rises again after its peak, whether the target is hidden, whether anything lingers.

**Licence.** slashfx is MIT, `Copyright (c) 2026 KanghyuckMoon`. The bolt (`kink`, `course`, fork constants) and the stroke profile would be ported code, so its full copyright and permission notice must ship with ours: a licence file beside the module, a line in the source header, an entry in `assets/README.md`, and the notice in the production build, as the MIT animation library already has. Copy the text from the original repository then, since the local copy may be gone. The thrown sheet is our own design. No slashfx picture enters the repository.

**What could disappoint**

- **The torn paint at game distance.** A .5 m strip living .15 s is seen for about nine frames, from metres away. The streaks may read as blur, and the gain may be only "shorter and darker". This is the main risk; step 2 finds out cheaply.
- **Blood without wet light.** slashfx warns that paint alone "reads as silk". Ours has a lip and a glint but no true normals. If it looks like cloth: fewer, thicker sheets that break sooner.
- **Sheets seen edge-on** vanish to a line. The strip must turn partly toward the camera; too much and it looks like a flat card.
- **Lightning the user does not want.** They refused it once, and only the Test class uses it. If time is short, drop this one: the other two do not depend on it.
- **Pulse follows moving bodies today;** a pinned bolt does not. At .24 s that should not show, but check it on a running target.
- **Slashfx's stills flatter it:** a dark stage, one angle, 1.1 s of life. Ours have a pale floor, any angle and a third of the time, so they will not match its pictures.

**Still to check in code before starting:** that an impact's line starts at the caster's hand for Pulse as `bv-thread`'s does; that particles' own drag and the sheet's closed form fall alike, so drops leave the sheet at its speed; and how large the noise texture's cells are, to set the streaks.
