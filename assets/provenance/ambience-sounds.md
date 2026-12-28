# Asset provenance: ambience, footsteps and weather

## Hub ambience and footsteps (2026-12-24, not in this repository)

The first 22 sounds that `assets/data/ambience.toml` names ([ADR 0199](../../docs/decisions/0199-hub-ambience-and-footsteps.md)).

- **Real recordings** from the Sonniss GDC 2026 bundle, which the user has a
  licence to (used and changed freely in the game, never offered as files, never
  given to an AI generator): the wind (`eye-storm`: 344 Audio, Extreme Winds
  Vol. 1), gusts and maple leaves (`berlin-trees`: Epic Stock Media, Public
  Spaces), fires and the forge's ember pops (`pine-campfire`: Ivo Vicic,
  Campfire - Bonfire FX), the forge (`witch-fire`: 344 Audio, Haunting
  Ambiences Vol. 5).
- **Generated** with ElevenLabs sound effects (`eleven_text_to_sound_v3`) on the
  user's account on 2026-12-24, 11 takes, 825 credits: the church,
  and what the bundle has no usable recording of: fountain,
  waterfall and footsteps. Prompts and costs are private, in
  `~/dev/pitborn-gen/audio/ambience`.
- **Made ready** by `scripts/audio/ambience_sounds.py` from
  `scripts/audio/ambience-recipes.toml`: cut, filtered, looped, equally loud.
  Heard and accepted by the user on 2026-12-24, who chose the forge's
  recording and wanted the church barely audible.

| Sound | Made from, SHA-256 | Game-ready (Ogg), SHA-256 |
| --- | --- | --- |
| `ambience/wind` | `eye-storm.wav`, `0b06ba66c9be19455c767865b1aab9bec4f00680b3dc2b12c0bebff80c44446e` | `d859b14214c4a0c51e35c0d580d1d71513de0ace86d8440c9f7662903841f0d9` |
| `ambience/gust` | `berlin-trees.wav`, `db582c5d72e929ba2587bf19362da47ef18dcb1034f2940bf024cb1e2c38ebf3` | `29f8523c2394fd66ddf5a603a7a86e962151ec3fe9ae0c8e65036bdea3ec7ffa` |
| `ambience/leaves` | `berlin-trees.wav`, `db582c5d72e929ba2587bf19362da47ef18dcb1034f2940bf024cb1e2c38ebf3` | `0371aad441cd31ab846187f3a505bb1f9b4cccdcd35dcdab6152f20e707ed249` |
| `ambience/fire` | `pine-campfire.wav`, `291f6ca6fd5f00a57d445dabedaa766f7ca6b4738bb68d6063bcbd90c6071f5d` | `030a116f74dbda3f44bb407d30588fdf09e241348223f734fe5843f2cdaaea92` |
| `ambience/fountain` | `fountain-2.mp3`, `f831288d19f10e0e77a7cd52f04b0fd2cf9befaa725389c92fadee8840b56924` | `a653f1181c38bca3f9630c3ae8fada146be8f82589e2422c5d5ae17635941b24` |
| `ambience/waterfall` | `waterfall-1.mp3`, `9c2ea787e5dcd1e245c4984516b09a89db6d9b903f6c24b1211b683d62898684` | `8d3068db771eefb2e7f3fcc9cd03fbeee40b6878a7fd7019297e88c9dc6b5699` |
| `ambience/forge` | `witch-fire.wav`, `b540691a76e13a9dc314b6d55f3b4da9be81543bfb4799ce110639ed2e5446c8` | `b2b93356b60d66f70bc652f7ecf0eac5ddd071cfbe4d72b02be1cdc46c664a34` |
| `ambience/church` | `church-1.mp3`, `1f54bb7e0419a1208a39953cc60eb7284c964e4fdf16a39e7e741890142d286d` | `e2089199ce12563d600ba6cc4a3bf8f6885da0d1a5731f7eae3520f0ffbe5c3a` |
| `ambience/stone-1` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `31ca94f7f05ee616da1bfc47bd278fc491a5092dd9496a30202e48f80b5581c9` |
| `ambience/stone-2` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `ac681d4495e531b14f36abdc8c4dd1b2a940bffc8e3e7d406490bf09be34de05` |
| `ambience/stone-3` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `ddf30a910748773e0496aaddf82f59ed73f0321090c71ac2e08480350426321f` |
| `ambience/stone-4` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `88d8e938a341f259df1510227525402701bef87a0cb13087e14394b420fcdb8c` |
| `ambience/stone-5` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `76e0310d09029ab5fabe14cc03f27ae3a8b8135ebe9bfa5c70b7582ca2e4bbdb` |
| `ambience/stone-6` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `b67499ff266486881739922476a05622bb5ec32a32294d43abd6024070b6fc42` |
| `ambience/stone-7` | `step-stone-2.mp3`, `7ea7650c0b2dfdb71cd748f0c4dfd59008e75924712183c4cb41ddcbe7133f2d` | `0fbd900feeb33a28951f022b0f4ea41831893f3e62ec373b1b10934c92244bb5` |
| `ambience/dirt-1` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `c725eb995dcdbdf644834d40dbf63b36c486a59d269d8720c364ab8c603dc973` |
| `ambience/dirt-2` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `90ea81d42993131521be5ccf8714fdda201b3ea8675e3a5f1bef8b7a9b72feff` |
| `ambience/dirt-3` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `68b3d8fe2520b027730029d9a2bc95e2d89ff89c02d11c4083a494f08c41706f` |
| `ambience/dirt-4` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `31b4d3ef2d7630480ba81090a6cf244cd4607f159df29e91b4067bce87524c07` |
| `ambience/dirt-5` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `0c44cef573a2698c51edc477c83a44b87f9a739dac67606f7a78d56d5be655c7` |
| `ambience/dirt-6` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `7b23feb3ef8b987c77b19f5db51ba9f8df9e64bddae6d4e7dfe30d857ce0cce4` |
| `ambience/dirt-7` | `step-dirt-2.mp3`, `2b59f0acf14cd56b9884d7de3aeef42198a926d2bcbbebc22f90031d52741337` | `cfdba350d0397c35eda95db8d6cfde8f5aed8ffc164a0613f12c0eb07436ff5a` |

### The Drowned Cathedral's weather (2026-12-27, not in this repository)

Six more, by the same script and under the same licence; not yet heard by the
user. From the Sonniss GDC 2026 bundle: rain (`city-rain`: The Noisery, City
Rain), water on stone (`glacial-lake`: Just Sound Effects, Highlands of Norway)
and far thunder (`thunder-rumble`: Jake Fielding, Interior Wind Rain and Storms;
`texas-thunder`: Epic Stock Media, Public Spaces). The bell's toll is synthesis
(`toll` in `ambience_sounds.py`), with a real bell's ratios measured on Ivo
Vicic's Church Bells, which is not itself used. No generated sound.

| Sound | Made from, SHA-256 | Game-ready (Ogg), SHA-256 |
| --- | --- | --- |
| `ambience/rain` | `city-rain.wav`, `b91da0359fda43028cded0b18f9f3f4fc8fb1204144a70878658b322116ae9c1` | `164f2b8589b2df1b6b725c53588cdd3b69193492744d79b8431599edd7c07d2e` |
| `ambience/lapping` | `glacial-lake.wav`, `e3dcabb59adca22f2dbf8f281e66c681e5e96003f9f850e1c5b8218ab2b7d016` | `3bd9d2d99ff516e421c7225487d10577005f93aa6664ce1e1bad437ede4dfa89` |
| `ambience/thunder-1` | `thunder-rumble.wav`, `d85cd25e0877ade4939f50f8f4e046b9b94e15e7f4636824066e92cffd366a8b` | `9d9c98338d0968ed4e2e00f4425d44111b9d3e9497380bb0a283503cb6869da6` |
| `ambience/thunder-2` | `texas-thunder.wav`, `f2ae2e6e3ffbeb7fecd5d9cdf2feee67cdc3a5c8d564cab96f28e5808ae5d638` | `0db844ee62f31f5eaa28c073b8b89c6656c13e3d668fc29ba6c2e3980f00d402` |
| `ambience/thunder-3` | `texas-thunder.wav`, `f2ae2e6e3ffbeb7fecd5d9cdf2feee67cdc3a5c8d564cab96f28e5808ae5d638` | `d59cc89b2533c98737cf030e1c08be55001d47d60df47df68b4b317174181026` |
| `ambience/toll` | made from numbers | `3265bc8c73cd5e8a482aec113c310e01901f81ed9b6c7eb46497d10897c21616` |
