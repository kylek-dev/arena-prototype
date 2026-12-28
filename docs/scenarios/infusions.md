# Scenarios: infusions

### Scenario 120

120. **Infusions burn in soft air (in-game human review pending, [ADR 0180](../decisions/0180-infusions-burn-in-soft-air.md), no rules change):** try `?glow=<id>` for each of the sixteen (see "Weapon glows") in both the WebGPU and WebGL2 builds. The tip ends clean, with no star or ball on it. The wide soft glow round the blade is gone since ADR 0200; how each looks is scenario 144. Whetstone Gleam is neutral silver. Each must hold over pale floor and in shade, read at the game's distance, and still look right with bloom off (Low). Watch a weapon on the far side of the body, and the frame rate with several infused fighters in view.

### Scenario 127

127. **Infusion light stays behind the body (pending human review, [ADR 0180](../decisions/0180-infusions-burn-in-soft-air.md)):** look at the character from behind, the front and the side, with the weapon on the back, held and swung. A body in front of the blade hides its glow, which shows only round the outline. Chest, face and the far arm and leg take no colour from a blade on the other side. The floor beside the character is still lit. Check both the WebGPU and WebGL2 builds.

### Scenario 138

138. **Infusions of rough matter ([ADR 0196](../decisions/0196-infusions-of-rough-matter.md)):** replaced by scenario 144; nothing to check here.

### Scenario 152

152. **Infusion lab (development page, [ADR 0206](../decisions/0206-an-infusion-lab.md)):** build the engine once (`./scripts/build-engine.sh`), run `./scripts/infusion-lab.sh` and open `http://127.0.0.1:8020/dev/infusions.html`. Only the weapon stands there. Drag turns, the wheel zooms; **Fit**, **Close-up** and **Game distance** set the distance. **All** shows the 16 infusions with their names. Try each background in sun and shade, bloom off, both renderers, **Run**, **Swing once** at 1/4 speed, **Pause** and **Next frame**. Save an edit to `[glows.glow-crimson-oath]` in `assets/data/visuals/infusions/crimson-oath.toml` and one to `weapon_glow.wesl`: each shows without a build, with the time it took at the top right. Save a mistake: the page says what is wrong and the picture stays. Under **Blade**, **Air**, **Smoke** and **Trail and light** move a slider and pick a color; **All smoke** changes every cloud at once, and each layer below it can be hidden or set alone. **Copy TOML** takes the infusion and each layer that was changed. Beside other checkouts that have the lab: `./scripts/infusion-lab.sh "Round 10=../other-checkout"`.

### Scenario 144

144. **The sixteen infusions, each its own material (Hoarfrost Creep accepted by the user 2026-12-26 in the lab and the game; the other fifteen pending human review, [ADR 0200](../decisions/0200-each-infusion-its-own-shape.md), no rules change):** try `?glow=<id>` for each (see "Weapon glows"), with daggers and a greatsword, in the sun and in shade, in both the WebGPU and WebGL2 builds. On each: close up it looks like a real material, as well finished as Hoarfrost Creep; round the blade hangs a body of its own matter about as large as Hoarfrost Creep's fog (dark smoke, blood mist, fume, ink, storm cloud, snow, metal dust, nebula, crystal dust, ghost mist, golden haze, ash; Ember Temper and Wandering Moons are slimmer). Walk round it: the air is as thick from every side and nothing in it turns with the camera like a flat picture; Thunder Vein's bolts and the three moons keep their place at the blade. The air stays there at a run and shows on a sheathed weapon too; it meets the guard in a clean line; from the game's distance it is known by its shape and movement before its color, without flicker; a run leaves nothing standing in the air; a swing lays its smoke or mist along its path, gone within a second, and otherwise leaves almost nothing. Its light falls on hand, arm and floor, and there is none while Shaded. No bubble, no ball on the tip, and a body in front hides it. In WebGL2 the blade takes no lamp light and no shadow, which is meant. The first time an infusion is seen, its blade may be bare for a moment and the game may stop briefly (in the lab 0.4 s in WebGL2, 0.3 s in WebGPU): say if it is longer. Watch the frame rate with several infused fighters.
    - **Whetstone Gleam:** bare scratched steel; every few seconds a glint runs up the edges; short sparks in a swing.
    - **Ember Temper:** one edge hot from the middle to the point, low uneven flames on it alone that lean upward.
    - **Adder's Weep:** thick green slime from one edge, bubbles that burst, strings that hang straight down and part; one side of the steel free.
    - **Ashen Shroud:** charcoal with a few waking embers; torn scraps of ash that flutter, none like a hair.
    - **Rime Whisper:** black ice with deep cracks; snow blown off one edge in gusts.
    - **Scrivened Steel:** signs written one after another toward the point, white, then red, then dead; dark smoke that stays on the blade.
    - **Hoarfrost Creep:** frosted ice, feathers of frost, thick fog that sinks.
    - **Cinder Fissure:** dark rock with a slow river of melt deep in it; crumbs that fall.
    - **Crimson Oath:** two glassy ropes of blood wound round gray steel with glowing signs.
    - **Thunder Vein:** a bolt always alive along the blade, others forking out and breaking up; none round the point.
    - **Geodeheart:** rock broken open on amethyst, crystals on one edge only, a violet light passing through.
    - **Wandering Moons:** three broken moons on wide roads, dust in clumps and no drawn rings; a band of moonlight on craters.
    - **Pale Procession:** old bone; pale figures walk up beside it while it is still, and fade when it moves.
    - **Hollow Star:** a dark gap full of single drifting stars; splinters that fall in.
    - **Starless Maw:** one small black hole, the steel bent toward it, crumbs circling in.
    - **Vigil Dawn:** torn gold leaf, light in its cracks, soft uneven fans of light and no hard beams.
