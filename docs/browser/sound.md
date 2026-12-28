# Browser: sound

## Sound

Spells have sounds since 2026-12-18 ([ADR 0135](../decisions/0135-game-audio.md)); Sundering Lance, Rift Bolt and Fold Shut have them so far. **The sound files are not in this repository**: their terms forbid publishing them. They are read from a private folder beside it, `../pitborn-assets/audio/` (or `$PITBORN_PRIVATE_ASSETS/audio/`). Without it the build prints one line saying so and the game is silent.

To hear it:

1. Build with the private folder in place: `./scripts/build-web.sh`. It prints `Sounds: packed 16 …`; `Sounds: no private folder at …` means the folder was not found. After changing only sounds or their files, `ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh && npm run build` packs them again, but a change to `assets/data/sounds.toml` needs the full build.
2. `npm run serve`, open http://127.0.0.1:8000 and enter the game. Any click or key lets the browser play sound.
3. Wait a few seconds after the loading screen: the sounds load then. The browser console says `Pitborn sounds: 16 ready.`
4. Cast Sundering Lance as a Riftcaller, or open `http://127.0.0.1:8000/?vfxlab=sundering-lance`, which casts it over and over (`rift-bolt` and `fold-shut` work the same way). The lab starts a fresh round each time, which cuts the quiet aftermath short, so judge that one in practice or a match.

The interface has sounds of its own ([ADR 0197](../decisions/0197-interface-sounds.md)), in a second bundle from `../pitborn-assets/audio/ui/`; the build prints a second `Sounds: packed 22 …` line. They play on the launcher page too. After changing them, `python3 scripts/audio/pack_sounds.py && npm run build` is enough: no engine build.

**Settings → Sound** has the volumes **Master**, **Effects**, **Interface** and the rest (0 is off), **Mute**, and the mute for a tab in the background (on by default; a match found still plays), kept on this device. **M** mutes and unmutes in the hub, in a match and while spectating, and says so on screen; rebind it in Settings → Keybindings. A saved profile that already used M keeps it, and the mute key is then unbound.

**Human listening is pending**; docs/UI-REVIEW.md lists what to check.
