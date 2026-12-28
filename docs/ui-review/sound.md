# UI review: sound

2026-12-18: **pending human review, by ear and by eye.** The game's first sounds ([ADR 0135](../decisions/0135-game-audio.md)): Sundering Lance, a **Sound** section in Settings → Game, and a mute key. docs/BROWSER.md (Sound) says how to build with them. No one has listened to it in the game yet. Check:

- **The spell.** The charge builds for the whole cast and stops as it completes, the release cracks with the launch, the hit lands with the burst and not before, the aftermath settles quietly after it. Against the approved mixes the balance should be the same. Cast it many times: the grit and the crack change each time.
- **Cut short.** Move, stop the cast, get interrupted or die mid-charge: it fades at once, with no click and no release. Under haste or pushback it still ends with the cast, at the same pitch.
- **Place.** An enemy to the left is heard on the left as the camera turns; zooming does not change the loudness; a far fight is fainter. Your own casts and those aimed at you stand out a little.
- **Stealth.** An enemy that slips into stealth mid-cast goes silent at once, and makes no sound while you cannot see it.
- **Many at once.** A 3v3 with several lances stays clear, without crackling or a wall of noise.
- **Loading.** No crackle in other audio playing during and after the loading screen.
- **Settings.** Both volumes act while dragging; mute and M always agree; everything is kept after a reload; switching tabs silences and restores it. The section uses the same rows and checkboxes as Graphics. In a build without the sounds it says that this copy has none.
- **The key.** M shows "Sound muted" / "Sound on" where the nameplate keys show theirs, in the hub, in a match and while spectating (spectators did not have that message line before), and does nothing while typing in chat.

Automated Rust and Vitest tests cover the rules of all this against a stand-in for the browser's audio; no real browser was run.

2026-12-18: **pending human review, by ear.** The Nightblade's sounds ([ADR 0135](../decisions/0135-game-audio.md), amended): 28 sounds for its 22 abilities. **No person has heard any of them**: they were made in the style accepted for the Riftcaller and chosen by measurement. docs/BROWSER.md (Sound) says how to build with them.

- **Character.** Magical, soft and dark: breath, air and hums. Nothing metallic, gritty or loud, blades included. Name any that breaks this, and it is made again.
- **Least sure of.** Moonrun and Shroud the Eyes scored lowest. Hiltfall and Shade Pact are nearly all bass: are they heard on small speakers?
- **Loudness.** Quiet Severance and Dusk Verdict are the loudest; Twinfang Cut and Crescent Toss, pressed all the time, stay small. Eight quiet hums were raised by 2 to 4 dB by judgement, not by ear.
- **Once a press.** Hollow Rend and Twinfang Cut sound once, though they also lay or renew Gloomscar; a blow the shade repeats is seen twice and heard once.
- **Severed Word** is silent when it stops no cast.
- **Timing.** Each blow's sound lands with the strike you see. Pall of Night and Moonless Hour swell in on purpose.
- **Alike.** With one shared breath through the class, can you tell the spells apart with your eyes shut?
- **The Veil.** An enemy that slips into stealth makes no sound while you cannot see it. Its Pall of Night is still heard where it lies, as it is seen.
- **Weapon swings** have no sound yet.

2026-12-18: **picked by the user by ear, pending in the game.** The dagger hit: the first soft magical thud was "not real enough"; of four realistic kinds the user took the stab (three takes in turn, [ADR 0135](../decisions/0135-game-audio.md)). Is it loud enough, and not tiring, once a second in a fight?
