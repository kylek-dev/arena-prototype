# Asset provenance

## The Gladiator's starting set (2026-12-27, on trial)

`gear/gladiator/meshy-human-female/*.glb` and `gear/gladiator/meshy-human-male/*.glb`: nine pieces of armor, a file a slot
and body; `gear/gladiator/textures/*.jpg`: their textures, shared by the bodies
([ADR 0208](../docs/decisions/0208-shoulder-guards-follow-the-arm.md)). Made from code by this project: shapes, dense
models, bakes and paint all come from `scripts/gear` (`gladiator/`, `pitwarden/`, `smithkit.py`, `bake.py`, `paint.py`,
`export.py`). No generated mesh or picture is in the files. The shirt, pants and gloves are laid over the kits' own skin.

- **Reference only:** the designs were drawn with Meshy text to image (nano-banana-pro) on the user's account and chosen
  by the user on 2026-12-27. `form.json` holds lines traced by hand from the large shoulder guard's picture; the pictures
  stay outside Git (`~/pitborn-art/gear`).
- **Not used:** a Meshy image-to-3D model of the same picture (meshy-7.1, 4K texture, 30 credits), made only to
  compare the two ways of working.

## The Nightblade's starting set, Hushed Hide (2026-12-27, on trial)

`gear/nightblade/meshy-human-female/*.glb`: nine pieces of armor, a file a slot, for the human female only;
`gear/nightblade/textures/*.jpg`: their textures ([ADR 0208](../docs/decisions/0208-shoulder-guards-follow-the-arm.md)).
Made from code by this project: shapes, dense models, bakes and paint all come from `scripts/gear` (`nightblade/`,
`smithkit.py`, `bodywrap.py`, `bake.py`, `paint.py`, `export.py`). No generated mesh or picture is in the files; no Meshy
credits were spent on the models. The shirt, jacket, pants, boots and gloves are laid over the kit's own skin.

- **Reference only:** the design's picture (`~/pitborn-art/gear/nightblade-set/set-1-final-mask.png`) stays outside Git.
  Lines and widths were read off it by hand.

`icons/armor/*-256.webp`: the pictures of these pieces at the mirror, rendered from the GLB files above in Blender
(`scripts/gear/icons.py`, `scripts/gear/pack_icons.py`). No other source, no generation, no credits.

## Spell sounds (2026-12-17, not in this repository)

The sounds that `assets/data/sounds.toml` names
([ADR 0135](../docs/decisions/0135-game-audio.md)). **They are stored
privately and must never be committed, encoded copies included**: their terms
allow them inside the game but not as separate audio files, and this
repository is public. They are read from `$PITBORN_PRIVATE_ASSETS/audio/`, by
default `../pitborn-assets/audio/` beside the repository.

- **Tool:** ElevenLabs sound effects, model `eleven_text_to_sound_v3`, prompt
  influence 0.5, generated on 2026-12-17 on a paid plan; original prompts, no
  source recordings. The user chose the lance's takes by ear on 2026-12-17
  (version 1 with the rotating grit and crack layers), and those of Rift Bolt
  (version 1), Fold Shut (version 3), Seam Collapse (version 3) and Seamrend
  (version 1), generated on 2026-12-18, that day. Of the Riftcaller's other
  spells, generated the same day, the user chose Score the Air, Stepthrough
  (version 1), Ashfall Breach (2), Soundless Rift, Repulse Seam, Interstice,
  Warp Mantle, Reknit, Frictionless, Bent Haven, Brimming, Pocket Fold and
  Unthread (3), Elsewhere, Stretched Mile, Misplace, Pare Away and Crossing
  Seam (2); the number in a sound's name is that of its take, 4 to 6 for the
  second round's versions 1 to 3. The Nightblade's 28 sounds for its 22
  spells were generated on 2026-12-18 from the original prompts in
  `scripts/audio/plans/nightblade.toml` (1,466 credits, the user's cap being
  3,000) and chosen by `scripts/audio/spell_sounds.py` from measurements;
  Draw the Veil's was the agent's pick. Its daggers' two hits were made and
  chosen the same way that evening (30 credits). On 2026-12-19 the user chose
  new sounds by ear for Repulse Seam, Hollow Rend and Twinfang Cut, from takes
  made that day (305 credits for all that were tried), each laid over the
  others it names in `recipes.toml`. On 2026-12-20 they chose Quiet Severance,
  Hiltfall, Crescent Toss and Twilight Reel the same way (276 credits for the
  takes of six abilities), then Dusk Verdict and Severed Word from a second
  round (101 credits). The sound every interrupt shares was made that day too
  (67 credits for three options), and Moonless Hour, Nightburst, Pinned
  Shadows and Become the Dark (433 credits for the takes of six spells), then
  Feast of Fear and Shade Pact from the next round.
  The daggers' hit (`nightblade-swing/slice-1` to `-6`, the user's pick of
  2026-12-20) is not generated: six slices made by layering recordings of the
  Sonniss #GameAudioGDC 2026 bundle (royalty-free, commercial use and changes
  allowed, no credit required; its licence forbids using them to train AI),
  to a recipe measured from reference hits the user likes, which are not used
  in them. The recordings stay private with the takes.
  Gloomscar, Crossed Blades and Moonrun were layered from the same
  recordings the same day (`gloomscar/hit-rend`, `crossed-blades/release-steel`,
  `moonrun/release-rush`), the user's picks. **No person has judged the
  rest of the Nightblade's one by one.**
- **Made ready** by `scripts/audio/prepare_sounds.py` as
  `scripts/audio/recipes.toml` says (trimmed, scaled to a peak of 1, encoded
  as Ogg Vorbis at 44.1 kHz with python-soundfile 0.14.0).

| Sound | Take (MP3), SHA-256 | Game-ready (Ogg), SHA-256 |
| --- | --- | --- |
| `ashfall-breach/hit-5` | `78c5bd262f8b8e090bbf22f9b5d9a643803fdba90ce94e801ec2f693f6dac2ab` | `387a9057940b1a8de76e8fb74cd5f446836785b412fd86be995b3805eb01075f` |
| `ashfall-breach/open-5` | `e5617a982b3697b0d18e0be58a9f4f0e8557ebbdf92de014a9cb5b5df46d08ac` | `b4a3056ccbaf099eb81234f9807a3443d37ef7544ae82c493dbd7cd78494949b` |
| `become-the-dark/aura-end-tar` | `794a3e3084f4efa4a0611c7392b4c3766af567c3b193dc40e93a185dbfaadfd2` | `e3e0500386db384f21cf36999019084cf942e48f87966079f4f67af34cac84fb` |
| `become-the-dark/release-tar` | `4618dc2b8cfeaa316f25daad75a7c0f78b0be8bdc443caf71b41f4de795ee8f5` | `8b50c3d4f0988a3b4d87cad2c6624daebeb7511bcc1462971fde71554ff04120` |
| `bent-haven/end-3` | `6bf389b6e342b36be309ae8098b96c02706291456047fcefebaefc47c4b0e00a` | `6075584142c7caca03aea216b46821e5352cf0ce1a95da43832936b58f3ae4c2` |
| `bent-haven/open-3` | `9a117d9dceb2b7e6905d9ec5e559387ff6be517433806f8befb9c54595e0de3b` | `8bb204d6dab881d6a5c8c1a2e16f9eb5b4c2b660dcaa4b096d84ae09868ee4a3` |
| `brimming/start-3` | `f953ca10ed925dade0b7d5c3e8e2ec3d44839dc6aeabb6ad90f6797b2cd2cab8` | `0d40a4308302a3a1c8d5f82a6f79d1d8904a4d58781bcb841446b6320994c60c` |
| `crescent-toss/hit-thunk` | `eb3bf92506dbc131f1e270c57b243c3ece643e678f62676b5a484cf55e1c61d0` | `822492407071eb215c7cc0f902763977af5c08e997e5fd5a014be40e160627bd` |
| `crescent-toss/release-whip` | `285f93b56e18c1b308d711ba1a29b51d59de6c2ec27518537d59a6b13cfc1fcd` | `eabcb4fe8450077c34ed914d0272d8cd282490958ce63d0255e48885b524c6cf` |
| `crossed-blades/release-steel` | `cfe7d7f240eb6180354406e70c156e5df74f3bb2cf175cee5537ca7ba1a7deb6` | `d723dad8cbb75d57b4bc8df6423a507244b9231928f46c74d9a62644cc9d3c8d` |
| `crossing-seam/arrive-5` | `8c7de6052f1bd6261e2ee783875f50fb73cb96cbebd8403362f0e4fcd5e99ab8` | `99ea526176f6cab85d3f749e0bafb1cee2d267aff2726f2c7c2361908de3049b` |
| `draw-the-veil/release-1` | `0ef56ad44f037adc6f8d38ddc71db8270722b94245fa8509a0e06a01a781bd7b` | `a4d2d8cd82fb6f688b334664653613a542115125dfae9f0bd291ce7863c85e82` |
| `dusk-verdict/hit-wrench` | `529c95aff8db9733e9347642a40017a6a01a1464c31edfdc606537372a5a3ba8 + 79473b6a0a8edac7066d67f3ba9eaddc6e8e651014e4df6e10d0763a1edc6a05 + 7a4a9c2e7e16f74cb935f562f3215871136a8121e3d41f09e3272afe36ebb4e6` | `6105d0ce4b2704327245a39d2d3b427f1972a6feb9cc2bd000d19490715d9b19` |
| `elsewhere/charge-5` | `86bdea01abb0325638f47860dfd1d8b04a52c0e02394a81281e10e21bc0c4cd7` | `5fc92116f87782290faf83850fb290bd3bfefa54b542fa8bbc5c26bf6a42575c` |
| `elsewhere/hit-5` | `d388d70b460fe2fb32636bc149811034433d54f91627deaa6402ea4eb4ba3d0e` | `250cd252b6793001a0dc3b90660a2280cef94ac91aa149967cac8630177915cf` |
| `feast-of-fear/release-oil` | `a4c5ef4041d007180f46a8ee858479761e06956f9e29133bf2bd4f4bd9464332 + f1de1d7ee49988061b3b4417118fedc4816429f1bd85fb592c3b0c4862603676` | `76d82c49beb35b30463778b9a733025fe112be0d20e048e7d4eca51312d73846` |
| `fold-shut/aftermath-3` | `a6663a0289b3dd7290aff27bf6c93c76dd84c618952ddc72be48c23b8e1d4c09` | `c6528a9eaa7c53f56300bd3fecce80489bb533325e0010ca0aacc749fb520a96` |
| `fold-shut/charge-3` | `1ed56b169755f74374411049a6c04daafd8e6ffbd4a175524d8f2d54b78a57bb` | `f2606998d441e63729546fc10562c0acc3c6f5410562ad96693d1695d5cdde62` |
| `fold-shut/hit-3` | `c061f858608252d26bc15743348d3329e7290f7e40524bfe800c189702eb21b9` | `f231843adef4d3113ed7fdab6cdfaf86b1de49dfcdfb72ca704e294c92695efe` |
| `frictionless/release-3` | `7feb27f5f2babd727f20a6e9faa2088da00d0ea22df1dfd4c560a0259a33b452` | `c969280a051092c49e9f1518012717a77adf8d5bf7dc015158154925f44ef64c` |
| `gloomscar/hit-rend` | `e2bb196f6261e03a4aae5a6dde509e963921f3d50ff9ca1ca43a96daeccc792e` | `6a2f02d859c742e227ac46b187a4acee835f2d27d4cce3eb1b31be9368370e5e` |
| `hiltfall/hit-hammer` | `3be25b35204d21852ae0096bdaf2ec97b6fa95d8848932c8fd568c5862013936 + 9286829794bddf03a3b22cb14812028bb39137ace0865180b63e26068097fc6d` | `0216820d4726933a4d17f94242f5409784fde239486614f0e5dbbebbdc831fe8` |
| `hollow-rend/hit-slash` | `b5372859e4a0cf9bb716625e16fa7b138f204ef23003478ee0eec30d7adda172` | `fabeaec2c3890ced24a76a1b4df63967fd58f0ffd675adf44c2581c57f14f161` |
| `interrupts/release-shut` | `c97b38b4d38b8f0efb9c2ad24b6369d1e3c1f57636a3a240374f0b77f4c8c805 + da81ee115a9dc982a81e298c6452cf595f0b93552a63e62155ad51573fcd895c + 039d0efde0ef918c109cd57f09e2bb1d3d10589dd0ce0bc2c8219b016b76d617 + adbc02123f7ea1714098296a29da20b0d4e7ea7e7f052309e81d856d61527a69` | `a70aaaf6ee9b2f65413a0fc734df80cd728e19bcaca3dc2e7a344166873fa5c8` |
| `interstice/end-3` | `bd3e7f4982254007cb06e64bffe4531f5526ce89ffca495ce6ee69b50fecbb72` | `8eb811b2544dfceb1a2b25ef1cef0dc53003b81dec0b47cecef44e6b350f1340` |
| `interstice/release-3` | `bc7d22a1772a24af39659f44e943632ea32db82e197901fa22c1be42ecf15524` | `bcf2b772fb955dbe84456e5bca9d05d846b2d2341ea74ca10791454cbb142709` |
| `misplace/hit-5` | `2476853d9654ccc57c35e5a2e30069cc3940ce54026994463c1d0766225977e1` | `32d7c3c55059b8ad9d60c6efd4ccb94ddf4e03d8112d5bcc81e8df9d4bce6fbe` |
| `misplace/leave-5` | `bc70b4dbfda37fb1cbbee8f3e2c081594e92d827f448afd90cc09d5c43f05c92` | `e724e85f43dbf256936b5f39d9985ad7815faa09d28287bc764876f5c2157ef9` |
| `moonless-hour/aura-end-lid` | `f44dc0f9c782c491566f4ab923d15a51433d91f1e95aba241b5a062f718b41b5 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57` | `f39b3d8d25c5badecbd400a33e8fe0c8075ebd7af23db4adf66271b7a4fcf880` |
| `moonless-hour/release-lid` | `2ffd55bdc034a174155b6db52d0f8f97a69d2b79f41683dfda83283c44cebe6c + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 2419192620f56405829f015b958d700f8c3d45502915298f8076cbf21ad1aab5` | `8a14721dc2efee90a93ac375735b27781097d73cd77cc3cd9f60e25b2dd2fce3` |
| `moonrun/release-rush` | `6b95d2302e17f7d9c8442176817e379c4ca0ecee8277044ef292761ce3cb6a28` | `dd37d3b0d913817e3ead87887837009b7ff283f4ba553857980a8ea55a0b2a2d` |
| `nightblade-swing/slice-1` | `76d424c0349c06f3118e32fe10b3270107348bad61dd72715beff8ab5c6b236b` | `1a887d02ad26789056432201ae66c42d1cd0517e2716032614a2b14b56fa1988` |
| `nightblade-swing/slice-2` | `41c26b4f4b0e3a5cff97fda8ee97fdee0b3ebdca28a82785a6a0d0bbfe3f2ff6` | `e6ef6397e57c1fa11e44e2f6b824a280b30bff381f8b8a783c0ee29dc1a43172` |
| `nightblade-swing/slice-3` | `19e670d230753b04b68bcd6c5f9187fa54d11ce14d373bc32445a2750743897c` | `88cfa7ddbc9ce80c058d1a88245824b8305994c73402c20caeea88905dd4cfb3` |
| `nightblade-swing/slice-4` | `5433f3880f50f153b3e31e62a80c784a279bb9052aeca9d2e75f5ba4e1aed8dd` | `b7eca8ffe2158ac8ffef7086f5d7739acc3f69171ea8b195fa70ddd14d842c6b` |
| `nightblade-swing/slice-5` | `35b2455af5b43f6d9e9f5f668a4db4563014c2e6d12db97d72213b096425b370` | `40e13a5e3ab43bd9cc6f8fd5fdc5148b320ae89644cf6caaaaa0915c86bff5b0` |
| `nightblade-swing/slice-6` | `ef5f52535df315769544e0adea7e6ca5258cbc560d615d3c32e369c6563622cd` | `7a3ce7ff178d23b9aaf56356cc62a6c00abba1294bb62f863cd37a259c083de3` |
| `nightburst/release-banners` | `17839e3599c74499faf6d012688d1ada58201b0582badfca661ac12ea5644283 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57` | `5d4994ae1bfb4695480902f167d3cb1005681e1a0cfea2f18ac739ebc9668aab` |
| `pall-of-night/ground-end-3` | `b6cbd19b800e9542b3408985e7bb7a89300d6fe2bc20e988a2eb98d6f829ac4f` | `a4cd4ab8a5ff39d9d0a665eade728f8b6e0ff690c900db4cf1cf1872027c58ab` |
| `pall-of-night/ground-open-3` | `4d42efbbf61402d73b1faeb2328b25bc6a684e5e5b0504866c15eab970428598` | `3b2575b03e8faf0deff996f6bb12adbd8f4ede71af42b61588892682a7784191` |
| `pare-away/hit-5` | `895a526dc21f2aa102a513c5004e93062474226e681b1b4caed174f27fa92cca` | `dec08d01aa221399759ea3dbaeb2087ec0de26e904da29dbba98fd74cc62075c` |
| `pare-away/release-5` | `bd0266397a36a00083939598d44350efa86e2dbaf1397e9baac96185b46a1110` | `a98eaf706a96ba57ee58ec31697725413ad2a5ec5caf9e986d0be857ab1a1acd` |
| `pinned-shadows/hit-stake` | `bfb5da46c5974b6b3bc615fe0d7e5ed0f0a54b9a85c3503f50e4b977e5fc8c1b + 4769629f10c476f826f6d87a9705d883942a1ad1150b1000df0a38e29ce08e70` | `ed5a03787fa9ccf288d9ca202ce162ab387abc5c2faef63f4114088fad36826a` |
| `pocket-fold/hit-6` | `82b53822070ee92fba56827bb39ebbc5a3609bc5f1c2aeded1d0430f28099467` | `7228818c1047be5fef4922fadda74d134da9a1040bce787a490bf02257889371` |
| `quiet-severance/hit-leather` | `f51d601389979e8f37ce0d25032241ee0f80d99aae11f63da7789e18da8bc608 + f1de1d7ee49988061b3b4417118fedc4816429f1bd85fb592c3b0c4862603676 + bce2d630e23f6652dce3bb034fb9fdbb528b5f04843d359ad356ddb910ff0874` | `2d73afdf9a9b5f2b97f886d46278ff09f26429147528f86b6a06cee84982118f` |
| `reknit/release-3` | `5fc218fed14434170a3d5be7ca67e53a09e6770942ba90b91292034ae34b10ff` | `5ae62dd5f0f95c495c3b0c799c0e98fdc88131c351cc1ad7cf6d75ad31ae65ea` |
| `repulse-seam/release-lance` | `3d7a520fed86162efe0dbfb00d923bc8b46d56b1e9ffca37309f1d51fc5d3099 + fdcbd56c6c1fe74aefa7b285a978d8a3934b27cd597214d407fa2b6c870d9e3b` | `f0999dda2b653f32acc7fcb786530094e2ce8619934574266f7fdfb24255a35e` |
| `rift-bolt/charge-1` | `ca171f60d84973cd60973afd5964933f4c202671dc82f33cbde85bf9c072cc3f` | `b79bf0c1203e7778bcdc7c59bc9c76e11cbdb25e2d61d22cc43a4df0ef28c3f7` |
| `rift-bolt/hit-1` | `9a2981b531d4895273180f2385a4e44ad44786b0314d7f432031287ef6cca414` | `2b35096650ebe5115c6a4017f37352b0c1f9a390e963288bd8087539b3f82bb9` |
| `rift-bolt/release-1` | `61bfa64dbb078577aca2da2e428774cba010be48d36cce2ec0cf13b5e8338182` | `1e519e22b96324f7e80ee8b3697e0c33fe0cba14194a427c4f0275400a2a1ba6` |
| `score-the-air/close-2` | `ed7ba41b4cc71bdd3f252fa0cd888b2bc38f1b0a95406e33e4118fafc3a5b7ab` | `42b3609edd5b71984b747520259f6862683cad943d34ef32401ad1802afac1b6` |
| `score-the-air/open-4` | `a8cf027f8c3ea90ce8e1ff71e19e1beafd09db502c4a2ffdbe2da6424449b385` | `b96c85c1f7f73a81ad7121e373d783d92037c0e27ab65dccba1e59bd7bd7567b` |
| `score-the-air/release-4` | `28b9e2e965d280bbb51ef36ce0ab736e6aa5775d957fd90d8fd78a4346d09ace` | `309253cbe7514427e37ceff8b4ec6940f0351f0b3f1f89dd7385387aaf1a90af` |
| `seam-collapse/crush-3` | `f2ec276b12d1e122610a6ffdb92b71159885284b3b2fd8a354826b9566214582` | `dc943c77f6b6ae1a6c2b67accb4227111b3e248021d8bfaad83d506657551882` |
| `seam-collapse/flare-3` | `7a99f13386a758027b691908e6ef2e77fb10e77c1cfb14cb9c9ff310981b695c` | `0737a605fd587d6fb6df21c737229392a333eb852e33f98abd7f25e1dc1da353` |
| `seamrend/release-1` | `cbcf2bbca50f4b10235e0392d4a7c4ce3c2eae3c02b3303601e3dbf90a910ccc` | `2a38e8c1e1e164aee468072c923d9d9249985a6efce2c629e18f95be394af024` |
| `severed-word/hit-snip` | `83db8fb8c96e439e74ba16fe182ff50434c2297771410af6c38675951b4e2b2d + 5bfa8b5abed46f0b0043b781e21213ecac0fcbd3600e41457fef50a8143d13b3` | `7b93e237789e6f42e2f3e1ec59952ba08fc1b4c47cfe942cefa57b18c4883b4a` |
| `shade-pact/release-anchor` | `bd6609c36ccebe95b571275e504db8e428e5b2b8bcf932c5a11f45802ee0a24f + 4769629f10c476f826f6d87a9705d883942a1ad1150b1000df0a38e29ce08e70` | `fe24ab82d60e46215e7847f0b993a723d2b5dbea4cbf2ef3e9ad19fa5407ddc2` |
| `shadeslip/arrive-2` | `7ee495c6d73066c14d0f465a35fe4cf94d49957922aed121a1fff2bcc2222e7b` | `42e8266fcbfaae897c72261763595a703565265cda1554e75225c8a7598ba913` |
| `shadeslip/leave-2` | `056f5153e20a5f9e855ea5b51339114449a32f2f224a7114f1f4e167e9f3f02e` | `f694a66b000c2e50cc9113e1965f2ed0b0fb3bcf1f4e7044ae85205e3b4c9da1` |
| `shroud-the-eyes/charge-1` | `a24393caf3c62655ca083bc04bf5bdb3f0f80fa301a3b9ca7c8c99bf66f6dbd6` | `04bb53805386545c8f9fa3b69b9f7472bf5d5977c61d60dac4f7600dddea827a` |
| `shroud-the-eyes/hit-1` | `7d9a9d35dad6552d42dcc138a77e241ce4d2ead4755746bcdb629d71f992714c` | `e42cd7b7bbd5328d36bbb7b8c890cb0aa364558dca7fd4805edb03286a6a3583` |
| `soundless-rift/hit-3` | `a4145bd960a1799706fcab2d31d7d48df0d9d18d60ab999f75359eace7be32aa` | `a4823e3ddef98135a774e79a2e07e0898627d90736eda687e4af4e140b49bade` |
| `stepthrough/arrive-1` | `2b8910ac89c81bf9e371d3c4625000cf21b4552e6013162de2add250e3ae6ff6` | `487502450e1511467950bf9ad0bf48dee37068645b89c5c01d2d240df630f0ef` |
| `stepthrough/leave-1` | `3e630d7891294b9c6141ba11c1c9f1f5974c3c7442fb5b5827e2f4e84cf52b88` | `bae9fe16e62498772abf91d03e23db0fc35ae1572a158edfaaba30106d4a6410` |
| `stretched-mile/hit-5` | `cdbb69a1b4939347d4effbff4ae9bfa59e12fe7c8a91f648539f7be7e86a3e15` | `f9ea595561ca9855066b97da57ff55a902f7e49c2279bbdb04e53af61f0c1784` |
| `stretched-mile/release-5` | `7c7f58ec2df2963a495e5dc20a349e06a8da576224fd704ee789102bfa828e6e` | `009dd0ac578dc13cd4951d93d1a357b79d1ca6bf439be1f82787bb91b1ad79cd` |
| `sundering-lance/aftermath-1` | `36fd9a4ff455db79d9fa1531fae0912fce43d794c75b6a44e8b007ef2af8bbdc` | `cb44698efd186b0944e9e836f53fbaa993f766725457d538fcb55239cb449c72` |
| `sundering-lance/charge-1` | `ec305052d0074517be19088921a9c1f82c956ab3ba08f14cde8e1a39382ed436` | `098485f1036251fb21f31ad93057f647c0c2f679bfc74f66803ec37b182ee9d0` |
| `sundering-lance/charge-grit-1` | `9a311be2f7b18dd04cc52176c47d02f0cf4dbdbb8e93e3b8a20bd157ff39f725` | `0a7c637a96eaad21f300e2af4bf89c222b60e91682519adc3652feb4596fbfdf` |
| `sundering-lance/charge-grit-2` | `349af26472766c1ee6a5c3c8b261fd1ef78e9e48880d48965d603d15b1480362` | `7dea9456506cc9e33d2682f3c53e41e3dc0a7bb2547007fc9f806b0372982f2d` |
| `sundering-lance/charge-grit-3` | `be943daeb66ad49fdd50f4ff81d7e989562f9a12dba9d4fbbc32144a3315382d` | `a648e528ee2350609e06dfbbbbb70e4e5ec80f95518efc39f85eb0d924ae2e0b` |
| `sundering-lance/hit-1` | `605811ddb6d4f2e409cc8c3ede7677af083f28f96e5945f79e6f257abbc5f322` | `827dc7ddea1c59a91e8163cd9f757032ff854dd92aa6e84c462b3f344d7a600d` |
| `sundering-lance/hit-crack-1` | `47aadfc446db2b78bb49540b0d5b12c81f9d60ae686f06d0b9cb90b9aca9f97c` | `16c4f048034b16e25ac5a3d566baf0a2d0754ac7570a8afe99cac7e23d96501f` |
| `sundering-lance/hit-crack-2` | `c9da01abdcff0c813b1c2464c6bb297834e7606be3f54ea96cd877a37dad66f5` | `7f9c9ea6632be4b27b741367f5512ac97b7301aa5f09fbabfe60b26e4b5171d9` |
| `sundering-lance/hit-crack-3` | `ff3ccff83e7ee58323b402ec807a7fe3c95b2ed58f050acb7f69c566a8632563` | `79d7ba83c469f5a46ba095fb4f60b18ea9e77ee54fbc76cfdd22cd68a3084a49` |
| `sundering-lance/release-1` | `cd4bebf4167ec98b0cda903c5dd0548a6a92a873c1e200ec923f2e5725a298da` | `57db50600415674ec2d6da044e2b45b95c298627b7a6021aa9e1da2600d25915` |
| `twilight-reel/release-rip` | `434970d968a93e07660cf2b5b406e90bcb23e6c2b2e15de6024eac06b395631c + 411e8744616150e063f65b64e40b849150ac2b5dd74d094f84a3ec45eba05e75` | `82fc3c989fb04c6aac90427ca754bf8043a58f4a26b6b0823dbe400f2cc71af3` |
| `twinfang-cut/hit-steel` | `653d93a580cb3bd7f6dff976c1f31c8dfb8bf57cbf0da3088a50a4c45001b1cb + a3bc010569dfaa317e3ae08c65004faa8fb4661e4a7b201e2345409aa8d35f02 + 0896b7342d47b9d3c20212a229960a469f0d419096aafaf4ff9c36eaa02d0bb7 + b0801fc336b79f612ff865acd2701b18c5d9d629d35307f6e96c15925f562e4b` | `b9443f022692b8ae72e5254783a1b76b391c436795c835eb66bcada11f971e90` |
| `umbral-double/release-2` | `02870cca004dc6c90a8dbfcb80d7096ffcbb8d4103519988463ad7f25627003f` | `21f0f121defd70d2fd034112db0d9ad8c90d92776198de541c25b184dc818911` |
| `unthread/hit-6` | `5c9a95fce64dfa08557ba185020fe9ab96ce64c0d9555763adb7aee67e09e4a9` | `411bd18d41d298dc7c160c682f2bd86e6d6698e7953892b58099211bf7c286c6` |
| `unthread/release-6` | `6db7754a78afb46d6eb5369ef85d3f7aff2688ed68d857c799584ee5fade1eea` | `aa7c299bff3b91992e9b68bdd5ccdde3bbaaf5eac673abff17a52b2712e152fa` |
| `warp-mantle/end-3` | `7227be9f2a645015d8583b4c4b4229dab3489a6c3a23adb8f168ece3d7a45f56` | `9705a589b46a4faf20147818b027c6f96aade51e6d632c7399d4729fc09ef285` |
| `warp-mantle/release-3` | `44474f57d2070126289b9c9b74b4cb13776808ec67a583e32c4fa55f2336b361` | `dfdcd613fafb3b80bfe7a8e885dd4295ab25de38db3a54fe809eb30516f48264` |

## Interface sounds (2026-12-24, not in this repository)

The 22 sounds that `assets/data/ui-sounds.json` names ([ADR 0197](../docs/decisions/0197-interface-sounds.md)).

- **Generated** with ElevenLabs sound effects (`eleven_text_to_sound_v3`) on the
  user's account on 2026-12-24: 126 takes, 2,058 credits of the 3,000 the user
  allowed. Prompts, costs and all takes are private, in `~/dev/pitborn-gen/audio/ui`.
- **Chosen by measurement** (`scripts/audio/ui_sounds.py`). The user then heard
  the first 90: they kept twelve sounds, picked `window-open` 3 (swapped for 2, the stone slab, on the 24th) and refused nine,
  which were made again as orchestral cues (takes 11 to 14) and are not yet heard.
- **Made ready** by the same script: one channel (the cues two), trimmed, faded, matched in
  loudness. The terms are those of the spell sounds above: used in the game,
  never offered as files, so none is in this repository.

| Sound | Take (MP3), SHA-256 | Game-ready (Ogg), SHA-256 |
| --- | --- | --- |
| `ui/window-open` | `window-open-2.mp3`, `b5463b7f011104715b82499ecd5ca4f788e2304f9b33a696f777d2c97199a93b` | `b58f71c48de21c4d2ab05198b15a1a128c4e2564003bdb4dc69fa70cf0b1a58c` |
| `ui/window-close` | `window-close-1.mp3`, `a376ab4cd8aea1665ad204128bc03b25807d3fa4d5db1000c094e964a0dbcd55` | `1d4fd0437d969cdfd22e895529c85f06dad219c5e380f1d663c9cc85b342b729` |
| `ui/tab` | `tab-3.mp3`, `baef2eccd359ec74ca7ff5773ee29c2c90101374e04b677538e7536322b51d7b` | `9a6b4c6c37a028e3d14d40d9652795a7531920c8c4cfe130466fb976cc936231` |
| `ui/press` | `press-4.mp3`, `c890881e587282da4a0893515c72b4b77ecd3880cc32d0ed48f273fa2b93a3db` | `ac44e3e782b2a86847394ba41d8ff1b24f920ef6a3162e0f42ed8dae7735fff2` |
| `ui/confirm` | `confirm-6.mp3`, `71175d78839d231629130cb560895968bc4390e8171e721c6bd060025e8ccc0b` | `c4ec4aeeead2dcc7d5217ac694be4b6f40b8d290904954f3a29f5b8f3f21a9df` |
| `ui/toggle` | `toggle-6.mp3`, `01eca6ae5ddfb133639f97a5cd4ed21957e34eed61202a219062fe0400a4c61a` | `6a82dd02b5b9125e0d88fa29106c8a969fc7a69b86d5b311ff9675a4cccb8230` |
| `ui/page` | `page-1.mp3`, `e4015969cdf06743b8074bca768d11c2b3f050985396a6749594bd22ecdb3fa0` | `9fb6862b7b1c43eec86da3f548ebbe8e8c904b8289a1806cad18f6865cca8705` |
| `ui/pick-up` | `pick-up-2.mp3`, `329a5d19c4609aa882188b1342394df79cae0a179aad05b5b604697802e1fbc1` | `8c571f510a03acd98bb2ccab1357dc576659db00ae7611315982537150d5943f` |
| `ui/put-down` | `put-down-1.mp3`, `9a003dbc757faa31d7a1682c94ff97a4b6d22ded8f0dbc5fcabfe5703762987e` | `7b71e1d42cf580169abb4c491cb6371905354d703917d5d61911b26113f3fa35` |
| `ui/equip` | `equip-4.mp3` (the same file as `forge-3.mp3`), `da2710e3ab6e5a6e66e562370325e2cd17fc89929ac71c5ec2949ecb2056491b` | `1ef9651851f9fc7c3dcec4abf896fb23c436f46c144a23a7c2d18023cef8d28b` |
| `ui/forge` | `forge-5.mp3`, `8f3d7b4cbccda52aa627a500b397e2d862603e9c407d7474b2d6dc32d369a495` | `ff28933ac0041119596329d83aa1903d42d3a2baccf010cedfd2e8ca08c8d69a` |
| `ui/denied` | `denied-2.mp3`, `9785f7337462a4e42750e3f4bc1f627a2e058bc49f447747117d475113348eb4` | `cbc05d55da7e465f767fd46b6e4ef3be60906125dd274d32b24c88cd3172796d` |
| `ui/queue-joined` | `queue-joined-11.mp3`, `8d62351a804b1cb58434ec09f1ee284728d9fbcc0d62825aee3814f00f6d8559` | `5add08258d7047f8c8e550706c5f02b8af81bb6b0b36e3c5cb3c4daa0fdfa947` |
| `ui/match-found` | `match-found-11.mp3`, `cdacab40b9719cc98c3a0576404adebd81914e6982a1993980f41ca2aa5b9c46` | `4f634e045c0abd42f1bf6d47ae665da099908e9d4678dc9f94784a3c5d12f7c1` |
| `ui/countdown` | `countdown-2.mp3`, `d899539458504a3651b101616c18e8cae9788c09d515c993123f8a4eae5f776b` | `bb9a0a7c4a0ad612c69726aa321e8a4dfad069a8b51d9a5c133a734a783261c5` |
| `ui/invite` | `invite-11.mp3`, `3ffafabdb60ceca1aecf69b7c55cf37e33150fc2019a75d7175cfc49cc9d06e6` | `93a866a2cf2465262ca8748f9c977e7790c20dc6085bfb4ce53bc9dd22374de4` |
| `ui/whisper` | `whisper-11.mp3`, `877f80094038a0b8d5537c15f294ff0968cfea825d378f48d2099497f6848ee7` | `fd5164d699d94ad719c870e6284e05790a3574b6783c16ba19ef3164ff7cc7ed` |
| `ui/reward` | `reward-13.mp3`, `7a6d1f315d3df6d73b49f416f7d6621f822405bbff0ca05bbaebaf9bb369a437` | `d0e7784bdc40943d70418aff14867e6996ff1096fc42aa129dc1c26fec5287e0` |
| `ui/level-up` | `level-up-13.mp3`, `69259960e676b37af220f8f9b45130662be3a16875cac47b205e3749801f96ae` | `d2576b87777f9522922b36510d7a4a81436f907b2d87b4f18729aa663db49b31` |
| `ui/item-rare` | `item-rare-13.mp3`, `5ebae2e5c1e234ae2864a4e6b0cbd1556d0e820983522e7b0ddc147726709555` | `f39ad06cdafba4f2f4c0164d38b7a90a8c57831521e660009d62b089f7299ea8` |
| `ui/item-epic` | `item-epic-13.mp3`, `7c6f7687587280c19ad13eff05b097fc8a2fcba140f4ebfe98d1dd58e58cc02f` | `c924d6d84c5de6b87d8ffbc2fc128243b0c64d87c421c0d95e78a930c8edd505` |
| `ui/item-legendary` | `item-legendary-13.mp3`, `1696342b7357d014f2f6298fa32a55f61cbad8918a48e88e4614c177cb4cef80` | `1b0ecca75d0b69ece68fbc5ec7bfff7df45fe15eb551a675c893a04d4f8d959c` |

## Hub ambience and footsteps (2026-12-24, not in this repository)

The first 22 sounds that `assets/data/ambience.toml` names ([ADR 0199](../docs/decisions/0199-hub-ambience-and-footsteps.md)).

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

## Frosted blade of Hoarfrost Creep (2026-12-26)

`assets/textures/infusions/hoarfrost-creep-color.png` (SHA-256 `6ba2ff104b463be0a1523a034af2548f60bbae688beff194821c16ea55be88d6`) and `hoarfrost-creep-data.png` (`576cc82ade8fe6a706f497a8265a383292fe20ef9c2c1784ec615ce4759d66be`): one flat painting of frosted steel, generated with Gemini (Nano Banana) on the user's subscription from a reference picture the user had made with Gemini, chosen by the user, then joined to its mirror image and split into colour, height, light and frost by `scripts/vfx/pack_rime.py` (ADR 0200). The painting and the reference are kept outside the repository.

`assets/textures/infusions/hoarfrost-creep-fringe.png` (SHA-256 `bff87941673723a2c410e1f7b87706289e0b1defcf7af3c13d466ddee8b5e934`): frost feathers on black, generated with Gemini (Nano Banana) on the user's subscription, with a piece of the user's reference picture as its guide, chosen by the user from a mockup; cut, calmed and joined to its mirror image by `scripts/vfx/pack_fringe.py` (row 737). The painting is kept outside the repository.

## Paintings of the other fifteen infusions (2026-12-26)

The files `assets/textures/infusions/<infusion>-{color,data,fringe,air}.png` of [ADR 0200](../docs/decisions/0200-each-infusion-its-own-shape.md): `color` and `data` cover the blade, `fringe` stands on its edges, `air` was made for the space round it (only five are left: "The air of five of them"). The scripts were written with Claude Opus 5.6 (Claude Code) at the user's request, with fixed seeds where they draw by chance. Repository MIT license, no attribution needed; AI assistance does not establish exclusive rights.

- **Generated pictures:** Meshy text to image or image to image, model nano-banana-2 (Google's Gemini image model), 6 credits each, on the user's account with the user's approval. **30 pictures, 180 credits:** fire 42, liquid 30, spirit 42, stone 36, storm 30. The prompts asked for original matter and no text; they are given in short here and in full, where the maker kept them, in the notes beside the pictures.
- **Not in Git:** every generated picture, every target picture and the user's reference pictures. They are kept outside the repository.
- **From a picture of the user's:** six targets (Ember Temper, Ashen Shroud, Cinder Fissure, Pale Procession, Scrivened Steel, Vigil Dawn) are image to image from the user's Hoarfrost Creep reference, which the user made with Gemini. The targets were looked at while building; none is in a shipped file (Pale Procession's gave the shapes of its walkers, which are gone).
- **Packing:** every script is in `scripts/vfx/` and names its command at its top.

- **Levin Edge** (`levin-edge-color.png`, `-data.png`, `-air.png`, 2026-12-26): computed by `scripts/vfx/levin_edge.py` with a fixed seed, no generated or outside picture, 0 credits. A target picture was made with Meshy text to image (nano-banana-pro, 9 credits, task `01a2b5a7-8de1-7468-af22-cb8fa2ca8eab`), looked at while building, and is in no file here.

### The air of five of them

Smoke, ink, a storm cloud and moons (2026-12-26): **simulated or computed by our own scripts in `scripts/vfx/`, no generated picture, no outside art, 0 credits.** "Of before" means that part was kept from the earlier sheet, whose origin stands under the infusion.

Since the evening of 2026-12-26 the air is particles that draw the shared flipbook sheets ("Smokes of the infusions", below), not these files. The game loads two of them: `wandering-moons-air.png` for its three moons (the rubble in its lower half is drawn no more), and `thunder-vein-air.png`, which its shader no longer draws. `adders-weep`, `scrivened-steel`, `cinder-fissure` and `thunder-vein` are what `pack_air.py` packs the sheets from. The `-air.png` pictures of the other ten, and the scripts that made only those, were removed as unused; the Git history keeps them with their provenance.

| File | What | Script | SHA-256 |
| --- | --- | --- | --- |
| `adders-weep-air.png` | 16 frames of a simulated heavy fume | `adders_weep_fumes.py` | `03453b37bf042a31b7b738068162aeb410b00d6c3141d4cb3b64924919094aef` |
| `scrivened-steel-air.png` | ink let into water: five million grains in our own flow | `scrivened_steel_ink.py` | `0bf6f7ff490fb028cec7eba9447eb9b10e84b0f3d3a088d0e2c730163e4c9734` |
| `cinder-fissure-air.png` | 24 frames of one simulated burst of black smoke, and the crumbs of before | `cinder-fissure_air.py` | `ef5e88e6205a4124bf873bf041959e7195d971c64ae3691abaff0e20012255e0` |
| `thunder-vein-air.png` | storm cloud, and the bolts of before | `thunder_vein_clouds.py`, then `thunder_vein_bolts.py` | `c004be1c871b08e176feae71fb3adaa7b9e93e0aab60b528c03a0b009d9ab522` |
| `wandering-moons-air.png` | some 42,000 broken grains and haze along a road, and the moons of before | `wandering-moons_rings.py` | `a39bfc20f63d386293931531672b2fdd14ac23bbf1bad069ddcf95b94111e527` |

### Whetstone Gleam

| File | What | SHA-256 |
| --- | --- | --- |
| `whetstone-gleam-color.png` | ground steel | `abd7767dec3df103b7a999d57224dc7a3f72a9d6518d61599f4dae2bd1ab21c7` |
| `whetstone-gleam-data.png` | height, roughness, oil, bevel | `62164a8c02f342622cd4cea986f16b2391eed74af5fbcb8ab28b50f1860cac5b` |

No generated picture and no target, 0 credits.

Numbers alone: `whetstone-gleam_strip.py`.

### Ember Temper

| File | What | SHA-256 |
| --- | --- | --- |
| `ember-temper-color.png` | forged steel under scale | `c6c208fac903fb86a1873f11c6945111f76b826ab272d6839d09fe4574ec12a8` |
| `ember-temper-data.png` | height, grain, scale | `6430fd5b4776797c24168842bb37d3cb1da26bfbb8d091fe1d2747e232f6bd7c` |
| `ember-temper-fringe.png` | 32 looping frames of low flames | `d5f0f634b1d868d6da350c460a2e71fe5e138627e2b6530e69e1cac7ce5e25fb` |

- Target: task `01a2b2b1-8dbb-72d2-a881-5f4cfda5283d`: a blade pulled from the forge too soon, one edge yellow-white, low torn flames on it.
- Steel: task `01a2b2b2-1c72-717d-b0a2-afe628eda2d5`: a flat, cold bar of hand-forged steel, half under cracked blue-black scale.

`fire_strips.py ember-temper` makes the strip from the steel. The flames are our own fluid simulation, `ember_flames.py`; no picture was used.

### Adder's Weep

| File | What | SHA-256 |
| --- | --- | --- |
| `adders-weep-color.png` | black steel eaten by acid | `db12be25652e1a25bc58a9272a906e8fc30d410c1d0bf293ca9cdd7599aa9d66` |
| `adders-weep-data.png` | height, acid left in the pits, depth of the pits | `d09aced2b493f68e6d98d64e5020cff93b8c88245f65b7ef0816ee9fd9753421` |

- Target: task `01a2b2b4-1b4e-7636-a290-20da35af10df`: a dagger whose blade acid eats, under thick dark green bile.
- Steel, two pictures: tasks `01a2b3aa-182f-772f-b9bd-51c4265b9b9e` (deep ragged craters, bitten edges) and `01a2b3aa-2152-7410-a099-6330a1d45e9b` (old forged plate, one winding channel, few craters).
- Not used in the end: task `01a2b2c9-e720-7058-a341-a868b9ed3789`, steel with the bile painted on.

`adders_weep_blade.py` makes the strip from the two pictures. The slime is geometry made in code.

### Ashen Shroud

| File | What | SHA-256 |
| --- | --- | --- |
| `ashen-shroud-color.png` | charcoal in blocks, white ash | `3fc96ae65aa283b62a13ab09272c99e61caeaefab0f6e6a23ac8bc7638c2c77e` |
| `ashen-shroud-data.png` | height, cracks, ash | `1e75c72b06c7564375b2112299f09873dd9786f82077c96ed901733d241715ea` |
| `ashen-shroud-fringe.png` | torn crust of ash and peeling flakes | `9c67a46326119cfc7c9e3d16f10c4d18113a5c6e3c3031764b8ac211a5b9582e` |

- Target: task `01a2b2b1-9900-738a-90e1-ae62a1c329d9`: a blade burnt to charcoal, ash on its high places, flakes and dark smoke.
- Charcoal: task `01a2b2b2-289a-7467-9f44-d70abbe2d951`: a burnt plank, checked into uneven blocks, ash along both borders.
- Flakes: task `01a2b2b2-335d-722a-a4a6-c7791948c10d`: sixteen separate flakes of burnt paper on black.

`fire_strips.py ashen-shroud` makes the strip; `ashen_flakes.py` makes the crust from the flakes and the charcoal.

### Rime Whisper

| File | What | SHA-256 |
| --- | --- | --- |
| `rime-whisper-color.png` | black ice over steel, packed snow on one edge | `fe2dc7cc54ee1a32682f39e56a541ef35aa946ce190e72ecf808c319c8f01475` |
| `rime-whisper-data.png` | height, cracks and bubbles, snow, bare steel | `e2ead002bc993e3ac7fa77de90eba4c0fb24ecbcdfd710efbeeb453609d1b9e1` |

- Target: task `01a2b2b1-cbe8-766a-b00d-a616ad48550e`: frost-bitten steel under clear black ice, wind tearing powder snow off one edge.
- Ice: task `01a2b2b1-f292-74c0-9fba-f24866a023bf`: dark steel under black lake ice, white cracks, stacks of flat bubbles.

`rime-whisper_strip.py` makes both; the snow is numbers alone.

### Scrivened Steel

| File | What | SHA-256 |
| --- | --- | --- |
| `scrivened-steel-color.png` | blackened steel, soot and heat tint round the cuts | `7cd53bf29d0f6ba88cecb2f0609d7333086488eeba6f5abfa00f54439541611a` |
| `scrivened-steel-data.png` | height, the cut signs, when the pen comes by | `09e0369245519e6598b697bc3b437c21dbc0f0c4ad518704d2f2dd8395c0f3c4` |

- Target: task `01a2b2b4-4709-7498-aee8-1f5fc6fa7f1e`: scorched steel, crude invented signs cut deep, some white-hot, some dead.
- Steel: task `01a2b2b5-20ce-7146-808a-f0087a14cc98`: a flat strip of blackened, hammered steel, no letters.

`scrivened_steel_pack.py` makes both. The 26 signs are drawn in it stroke by stroke; the target's own signs are not used.

### Cinder Fissure

| File | What | SHA-256 |
| --- | --- | --- |
| `cinder-fissure-color.png` | plates of basalt | `de8a8c83310398eff1f104baa58d76cbe872f504757f9f8c1d7e3eabd0e721c8` |
| `cinder-fissure-data.png` | height, heat, rock | `6491729667992c28b64d4cc92df16685c6a0cec1bed6b6d4ff86b1d3a5accc1f` |
| `cinder-fissure-fringe.png` | broken lumps of rock | `6582abf5658d729a2f99ab064d94019ebc3a35b5c3dd247db52d701e02785224` |

- Target: task `01a2b2b1-8213-754e-b091-c395c8af5339`: thick broken basalt plates that do not fit, slow lava deep between them.
- Rock: task `01a2b2b2-1051-7282-b8cc-37428f967f37`: flat plates of black basalt with melt in uneven gaps.

`fire_strips.py cinder-fissure` makes the strip. `cinder_rocks.py` renders the lumps in Blender 5.3 with the same rock on them; `pack_fire_fringe.py` and `cinder_crumbs.py` pack that render.

### Crimson Oath

| File | What | SHA-256 |
| --- | --- | --- |
| `crimson-oath-color.png` | dark steel, strands of blood, cut signs | `dbdf06fcab8c233117ac0e72ba861b898dc1c5f6d476c2ddb91464aadf5fa758` |
| `crimson-oath-data.png` | height, light in the signs, depth of the blood | `d934c40cb0b872da8357955ccd3e37b9eef89d335de4b10e5d0ad703db73d951` |

- Target: the user's own picture. Which tool made it is not recorded in the notes.
- Steel: task `01a2b2b4-0c43-775b-bcea-f43f26588e35`: old forged steel with an empty groove and an uneven net of wet blood.

`crimson_oath_blade.py` keeps about 8% of the surface under blood and draws the signs, which are no script. The ropes are geometry made in code.

### Thunder Vein

| File | What | SHA-256 |
| --- | --- | --- |
| `thunder-vein-color.png` | bright cracked steel | `e7c28ff79abf8fad5bacdf083b48f10576528f0b78a267f3615f61e3dd20553b` |
| `thunder-vein-data.png` | height, cracks, crawling arcs | `72a94094d2cfb629e8cd149e6dc83f1d170b9e16a8a95fabd5f450bac4d488de` |
| `thunder-vein-fringe.png` | small bolts on the edges | `73df0ce72b117d3fd469117e0a476525670c428f92a502266a9117022541f8e7` |

- Target: the user's own picture. Which tool made it is not recorded in the notes.
- Steel: task `01a2b2b2-654b-77ed-8f4b-ccf526be6a58`: bare, pale sword steel with hairline cracks, some heat-tinted blue.

`thunder_vein_bolts.py` grows every bolt and arc by dielectric breakdown, no picture used; `thunder_vein_strip.py` makes the strip from the steel and those arcs.

### Geodeheart

| File | What | SHA-256 |
| --- | --- | --- |
| `geodeheart-color.png` | rock, agate and amethyst; alpha is height | `31d92a1aafed165d52559aadeef62dffb82e14eaf6387da1017f59041f655821` |
| `geodeheart-data.png` | which way facets lean, rock, clear crystal or bare steel | `0de1e3b84dadef0cdfea979692db6b0d5ce7949a45ca8e50d2e6f621265e77fa` |

- Target: task `01a2b2b1-b188-75e0-af86-64c383657afc`: a blade overgrown with gray rock, broken open on a long geode.
- Geode: task `01a2b2b1-ddfe-7387-bba7-88ecdbb24116`: a long strip of a split geode, seen flat.

`geodeheart_strip.py` makes the strip: only the rock of the geode picture is used. The hollow and its crystals are our own, modeled by numbers in `geodeheart_hollow.py`; the first version's crystal clusters on the edge, their painting and their Blender script are gone.

### Wandering Moons

| File | What | SHA-256 |
| --- | --- | --- |
| `wandering-moons-color.png` | tarnished silver | `90cca7c07c6e60c825a3abd09d073f4cb7abdd4efc33e1f9cf70a7d309a8f679` |
| `wandering-moons-data.png` | height, low light, bare silver, open sky | `fe8b8e5d979d3f438432e87b59919bfdcefcd60ca2f8a9d8213ccf985d480852` |
| `wandering-moons-fringe.png` | soft haze | `5a78161973c7113c5e002061794de17226cca20de7c3eb1264a56d607deade01` |

- Target: task `01a2b2b1-bfa8-7184-867c-4d51b021663a`: old silver pitted with craters, a cold band of light, three small broken moons.
- Not used in the end: task `01a2b2b1-e7b6-7272-bc22-53ebb2a585b9`, a flat plate of cratered silver.

`wandering-moons_strip.py` makes blade and haze from numbers alone; `wandering-moons_moons.py` renders the moons in Blender 5.3 (Cycles) and packs them.

### Pale Procession

| File | What | SHA-256 |
| --- | --- | --- |
| `pale-procession-color.png` | old cracked bone; alpha is pits | `cc511d5b6813a88edffbd306f2a6790986967b9048e97564c54c98dffc67140b` |
| `pale-procession-data.png` | height, light in the marrow line | `235e90f5b676973ed61d94ef8fb77a045828e8bb7fe91318a353954425008cdd` |
| `pale-procession-fringe.png` | noise for the ghost fire | `a5513cfb92d36bb35c053f694696d017705ade5fccb1ce1133fbc327590e6ca1` |

- Target: task `01a2b2b4-4ed9-7012-8bc6-3f1aecb0211d`: a blade of old porous bone, ghost fire, tall wisps that faintly suggest hooded walkers.
- Bone: task `01a2b2ff-e770-7119-ae83-353f2b48414c`: one flat slab of very old dry bone.
- Not used in the end: task `01a2b2b5-3744-7384-a6a8-d78a087a7bc9`, a first bone that read as bark.

`pale_procession_pack.py` makes all three: the first two from the bone, the last from noise.

### Hollow Star

| File | What | SHA-256 |
| --- | --- | --- |
| `hollow-star-color.png` | dark split iron | `4198f5ddfe0c27a43b996de0bb2ce70790c3013929ac3c353a2b4fb257a45d43` |
| `hollow-star-data.png` | height, distance from the gap's wall | `27ef3c3ca8f2d4a9ae589723a162a41e6b1117ab11a21e8552bb96641773950d` |

- Target: task `01a2b2b2-5a41-7075-a303-8f2cd9abe474`: a sword split lengthwise, dense starlight in the gap.
- Iron: task `01a2b2b9-f481-70d6-9055-15c511fa498b`: a flat piece of dark iron blade with one crooked gap, painted plain white.

`hollow_star_paint.py` makes both. The stars are drawn by the shader.

### Starless Maw

| File | What | SHA-256 |
| --- | --- | --- |
| `starless-maw-color.png` | gray steel | `b9edd206d572b8730ed7fb972c834dfa97b641a4bce29b3e6cf58e6e0470c792` |
| `starless-maw-data.png` | height, fine broken scratches | `ff0c0a3b869b1a294f0e6806fac77c9edbc8cce790f20b47f99c9a7f5e86f2d5` |

- Target: task `01a2b2b2-4c7b-7411-9531-d588918d68c5`: near-black steel with one small pit of perfect black, everything bending toward it.
- Steel: task `01a2b2b9-e7ad-7529-82b6-da8483284bfe`: a flat piece of blackened steel with long fine scratches.

`starless_maw_paint.py` makes both; the scratches are our own code.

### Vigil Dawn

| File | What | SHA-256 |
| --- | --- | --- |
| `vigil-dawn-color.png` | torn sheets of old gold leaf | `ba6a4710b48a9da19095e751934422028b1d2151a4c182ff6f0f19838d2546ec` |
| `vigil-dawn-data.png` | height, light in the cracks, nearness of a crack | `1a8b58ef9a895de8ccf712480fdc7e87c2c2761ade6fb10185bebd82d61c68a5` |
| `vigil-dawn-fringe.png` | torn leaf off the edges | `cbade4c52b6b262a792c098541bf8659aa02eb00a235559c6946e8b3bc46033a` |

- Target: task `01a2b2b4-4a99-750e-9109-bb4299ed69c0`: scorched, crazed gilding with white-gold light through every crack.
- Gilding: task `01a2b2b5-2de2-73ba-ab8d-e0a381016644`: a flat strip of very old gilding, cracked and scorched.

`vigil_dawn_pack.py` makes all three from the gilding.

## Fog of Hoarfrost Creep (2026-12-26)

The sixth and seventh sheets of `assets/vfx/sheets.png`, `fog-well` and `fog-curl`: clouds of cold smoke solved in Blender 5.3 (`scripts/vfx/sim_fog.py -- --puff 2` and `4`, `--name calm --resolution 128 --frames 40 --skip 0`) and packed by `scripts/vfx/pack_fog.py DIR 2 4`. Original work ([ADR 0200](../docs/decisions/0200-each-infusion-its-own-shape.md)). All infusions use them, each in its own colors.

## Smokes of the infusions (2026-12-26)

The last five sheets of `assets/vfx/sheets.png`, packed by `scripts/vfx/pack_air.py` from paintings listed under "The air of five of them": our own simulations and code, no generated picture, no outside art, 0 credits. The first seven sheets are kept as they were. Written with Claude Opus 5.6 (Claude Code) at the user's request ([ADR 0200](../docs/decisions/0200-each-infusion-its-own-shape.md)). Repository MIT license, no attribution needed.

| Sheet | What | From | Drawn by |
| --- | --- | --- | --- |
| `fume` | heavy fume that boils and rolls over | `adders-weep-air.png` | Adder's Weep |
| `ink-billow` | ink that billows as in water, 10 of its 12 pictures filled in to 16 along the way it flows | `scrivened-steel-air.png` | Scrivened Steel, Hollow Star |
| `coal-billow` | thick coal smoke | `cinder-fissure-air.png` | Cinder Fissure, Ashen Shroud, Thunder Vein, Starless Maw |
| `thunderhead` | one storm cloud that swells and frays | `thunder-vein-air.png` | nothing at present |
| `signs` | three invented signs, written, held and burned away | `scrivened-steel-air.png` | Scrivened Steel |

## Spell effect textures and shapes (2026-12-17)

`assets/vfx/sheets.png`, `assets/vfx/effects.png` and `assets/vfx/shapes.glb`:
the simulated flipbooks, the single sprite layers and the effect meshes of the
second-generation spell visuals
([ADR 0130](../docs/decisions/0130-spell-vfx-v2.md)). Original work; no
downloaded or third-party assets.

- **Shapes** (`shapes.glb`, SHA-256
  `9789879f98e3aa5ae704c5cc8c0a6a3740d79a8a168494218275440cd312cb96`):
  built from formulas by `scripts/vfx/build_vfx_shapes.py` in Blender 5.3
  (bmesh, no add-ons, a fixed seed for the seam's zigzag): crescent, swirl,
  ring, cone, beam, seam, shell, pane and dome, 124 to 528 triangles each,
  positions, normals and UVs only. Eight broken ones since 2026-12-18, the
  same way with seeds of their own and flat faces: gap, gap_rim, crystal,
  blade, splinters, chunk, broken_ring and broken_dome, 60 to 240 triangles.
  Six since 2026-12-25: rock_a to rock_d, the stones of `rubble` cut down to
  170 triangles by `render_told.py`, pour (a sheet that runs out and down)
  and mat (a floor strip), both from formulas.
- **Flipbooks** (`sheets.png`, twelve 2048 px sheets stacked (the sixth and seventh are the fog above, the last five the
  infusions' smokes above), linear data: red heat, green erosion, blue the light on smoke, alpha coverage; SHA-256
  `a0e348504d9e571c359e9f598af1acf776d81e52fc0131f5c14248793da76426`): `fire-burst`,
  `fire-lick`, `smoke` and `dust-roll` from our own 3D fluid simulation
  (`scripts/vfx/fluid.py`, PyTorch 2.7.1 on the GPU, fixed seeds), `shatter`
  from splinters modelled and rendered by `scripts/vfx/render_shatter.py` in
  Blender 5.3 (Cycles on the processor, fixed seed); packed by
  `scripts/vfx/make_flipbooks.py`. A simulation run again on another graphics
  card may differ in the last digits, not in the look.
- **Layers** (`effects.png`, forty-five 512 px layers stacked, linear data: red
  heat, green erosion, alpha coverage; SHA-256
  `dd25918c2ffd545866bd105a8830219e6678db339181e1f3c54078d420235dc4`): made by
  `scripts/vfx/make_effect_textures.py`, from seeded noise or from the same
  fluid simulation (`scripts/vfx/layer_fluids.py` and the flipbooks), except
  `wisp` and `crack`, painted from masters. `smoke` and `burst` were painted
  too until later on 2026-12-17; they are simulated now, and their masters
  are kept only as a record. `rough-glass`, `torn-rim` and `broken-pane`
  (2026-12-18) are drawn from seeded noise and cracks alone; they were added
  with `--only rough-glass torn-rim broken-pane`, which keeps every other
  layer's pixels as they are and needs neither masters nor simulations. `ink`,
  `ribbon-ink` and `blade-cut` (2026-12-18, the Nightblade's) were drawn and
  added the same way, and so was `coal-ring` (2026-12-25, the Sunwarden's
  Slagskin: broken coals raked into a ring; drawn again coarser and hotter the
  same day, to show from the game's camera). Five layers no look names any more (`flare`, `energy`,
  `circle`, `burst`, `torn-rim`) were taken out the same day, the
  others' pixels copied as they were. Thirteen since 2026-12-25, for what a
  Nightblade's abilities do (`rubble`, `stones`, `crater`, `wound`, `pour`,
  `gobs`, `cleft`, `scar`, `verdict`, `word`, `crossed`, `reel`, `drag`), are
  modelled and lit in Blender 5.3 (Cycles, fixed seeds, every shape from
  seeded noise) by `scripts/vfx/render_told.py`, original work with no
  downloaded parts, and packed by the same script. The painted ones:
  - **Made with** Meshy's image editor (`meshy_image_to_image`, model
    `nano-banana-2-1`, 4 credits each, 16 in all; balance 6,550 before and
    6,534 after) on 2026-12-17, each from a greyscale render of the
    script's own procedural layer as its only reference (written by the
    script's functions to `target/vfx-review/meshy/ref-<name>.png`, 512 px).
  - Prompts (each ended "Greyscale only, centred, on a pure flat black
    background, nothing touching the edges, no text, no frame, no other
    objects", with "vertical" for the crack and "horizontal" for the wisp,
    and "brightest white at the centre" for the burst):
    - `smoke`, task `01a282a9-6b31-76df-8a8d-e9602071f1c9`: "Repaint this
      as a single hand-painted stylized fantasy game effect sprite: a soft
      billowing smoke puff with visible painterly brush strokes and a few
      flat tonal steps, like a hand-painted fantasy RPG ability icon."
    - `burst`, task `01a282a9-7480-72f4-a84e-74d006289e90`: "… a magical
      impact burst, a bright hot core with sharp painted spikes and flicks
      radiating out, painterly brush strokes and a few flat tonal steps …"
    - `wisp`, task `01a282a9-7e6d-7066-a7d2-ef66ad1763a8`: "… one flowing
      magical wisp, a curved tapering ribbon of light painted with long
      confident brush strokes, a brighter inner stroke, a few flat tonal
      steps …"
    - `crack`, task `01a282a9-87bc-704f-afca-3482091eef11`: "… a jagged
      glowing crack torn in the air, a vertical seam of light with a few
      small branches, a bright thin core inside a soft painted glow,
      painterly brush strokes …"
  - Masters (1024 px RGB, gitignored) in `assets/vfx/source/`, SHA-256:
    `smoke.png` `d8c96cf7a24175a3123bc345a2fad9349837fdd2bcc153db581069f19fce7514`,
    `burst.png` `40f5b1cf8431c81c50be134cfb4107f48156ae2433f4766c4b640c302208383d`,
    `wisp.png` `32c81b681ec82b6523a37b6104e79b00044fd0377bdf2f512b2b46c813633308`,
    `crack.png` `6014d2b9c546431458ec69f8b7b7591f61e621ad231cfe1ee32c4882b76500fc`.
  - Prepared by the script: resized to 512 px, brightness as coverage and
    its brightest part as heat; colour comes only from palette swatches in
    `assets/data/visuals.toml` at draw time.
- **Style references** for the flipbooks and new layers were pictures the
  user supplied, kept outside the repository and used only to judge the way
  light is drawn (fine streaks, solid silhouettes); nothing was copied or
  traced from them.
- **Rebuild** (from the repository root; `$PY` a Python with torch, numpy, pyoxipng,
  opencv and pillow; heavy steps under `scripts/with-lock.sh`):
  `$PY scripts/vfx/make_flipbooks.py --sim fire-burst fire-lick smoke dust-roll`,
  `$PY scripts/vfx/layer_fluids.py`,
  `blender -b --factory-startup -P scripts/vfx/render_shatter.py`,
  `$PY scripts/vfx/make_flipbooks.py --pack`,
  `$PY scripts/vfx/make_effect_textures.py`, then
  `$PY scripts/vfx/check_sheets.py`.
- **Status:** shapes and the sixteen older layer names in use for the
  Riftcaller pilot; the flipbooks and new layers drawn by Sundering Lance,
  Rift Bolt and Fold Shut, whose looks the user approved on 2026-12-18.
  WebGL2 not yet reviewed.

## Black stone texture (2026-12-06)

`assets/hub/textures/black-stone.jpg` and `black-stone-normal.jpg`: the
black stone the hub's walls wear (first the town wall, [ADR 0072](../docs/decisions/0072-black-stone-town-wall.md)).

- **Supplied** by the user in the conversation on 2026-12-06 as a seamless
  1024² PNG. The user generated it with Google Gemini (image generation);
  no prompt or model version was recorded. Master (gitignored)
  `assets/hub/source/tiles/T1-black-stone.png`, SHA-256
  `9cfd8d80414d8ac91441a94c4440df325c3b8df9c59c34018b4cc524913d2d09`.
- **Prepared** by `scripts/hub/prepare_hub_tiles.py`: colour written as JPEG
  quality 90, unchanged; the normal map derived from its brightness (mortar
  low, stones raised), JPEG quality 95. SHA-256: `black-stone.jpg`
  `bb18faa12fd92092e65f0935f9f80b8451cbabb9e91ff754817eb8cfb7b305a9`, `black-stone-normal.jpg`
  `fda8c050b9c50346551e3d9ab3e2de226ea8f32939ff4c900af83ad847c97e07`.
- **Status:** in use for review; not yet accepted in the browser.

## Building texture library (2026-12-07)

`assets/hub/textures/buildings/`: 24 tiling texture sets for procedural
buildings (walls, trims, friezes, roofs, wood, metal, glass, cloth), each a
colour map, a normal map and for one a glow map, catalogued in `sets.json`
([ADR 0077](../docs/decisions/0077-building-texture-library.md)). Also a
carved stone trim sheet (`trim-stone`, eight strips) and a decal sheet
(`decals.png`, 16 weathering pieces keyed off magenta, with alpha), made the
same way on 2026-12-08 with the black stone and fieldstone attached for style
([ADR 0080](../docs/decisions/0080-trim-sheet-and-decals.md)).

- **Made** by the user with Google Gemini image generation on 2026-12-07,
  from prompts written in the conversation, with the black stone attached as
  the style reference; no model version recorded. Masters (gitignored) in
  `assets/hub/source/tiles/`, their SHA-256 in the source `PROVENANCE.md`.
- **Converted** by `scripts/hub/convert_building_textures.py`: cropped to
  whole courses or panels, stitched seamless along the least-different path,
  lighting gradients divided out, resized (1024 px, gold 512) and written as
  JPEG quality 90; normal maps derived from the colour (quality 95); the rune
  boards' glowing paint lifted into a glow map. Rerun it to reproduce them.
- **Status:** converted; first used by the fieldstone cottage (ADR 0078).

## The Black Minster hub (2026-12-24)

Everything that stands in the hub ([ADR 0195](../docs/decisions/0195-black-minster-hub.md)),
in `assets/hub/models/`; `models.json` there records each model's size,
triangles, sets and baked occlusion. The town that stood here before (2026-11-29
to 2026-12-24) is gone from the repository; its provenance is in this file's
Git history.

**Built from code** by `scripts/hub/build_procedural_building.py` with the
designs in `minster_designs.py` and `close_designs.py`, original geometry:
`black-minster`, `forge-hall`, `mirror-shrine`, `crag-gatehouse`, `precinct`,
`close-ground`, `crag`, `rose-fountain`, `door-pier`, `tree-bed` and the props
(`close-brazier`, `close-lamp`, `close-bench`, `vigil-fire`, `yard-rack`,
`smith-bench`, `goods-pile`, `cask-row`, `hand-cart`, `memorials`,
`chest-tomb`, `chain-posts`). They wear:

- the user's own textures for this hub (`hub/textures/buildings/`): made by the
  user with Google Gemini, 2026-12-24, from prompts Claude wrote, and converted
  by `scripts/hub/convert_building_textures.py` (seams stitched, green or white
  keyed out, glow and normal maps derived). Set, from the master of that name:
  `church-wall` (church-wall-4), `church-wall-cut` (church-wall-5),
  `floor-slabs` (floor-slabs-4), `floor-flags` (floor-slabs-5), `yard-ground`
  (yard-ground-1), `plain-stone` (plain-stone-3), `carved-trim`
  (carved-trim-3), `old-gilt` (old-gold-2), `coal-bed` (coal-bed-2),
  `floor-emblem` (floor-emblem-1), `minster-glass` (glass-rose-2, glass-rose-3,
  glass-tall-2, and glass-great-1 below), `close-banners` (banner-flame-3, banner-flame-1),
  `close-decals` (leaves-loose-2, leaves-loose-3, decal-leaves-3,
  decal-floor-cracks-2, decal-floor-cracks-3), `close-grime` (decal-grime-3);
- sets from the user's texture library (above);
- `crag-rock` and `close-puddles` (`hub/textures/buildings/`): painted by code,
  `scripts/hub/make_close_textures.py`, from noise only, 2026-12-24;
- leaded glass, slate and cloth colours generated by the build script.

**Generated by Claude with Meshy** (Pro plan, API) on 2026-12-24, image to 3D
with smart topology and 2K colour, from concepts Claude had Meshy draw from
written prompts; raw files in the gitignored `assets/hub/source/meshy/minster/`:

- `gargoyle`: task `01a2aaeb-7f1e-742b-85ca-48ab7c66a50b`;
- `iron-dummy`: task `01a2aaeb-79ac-711b-9d82-20d09e83255f`.
- `glass-great-1`, the great window in `minster-glass`: a picture only, text to
  image (nano-banana-pro), task `01a2abbe-d0b5-757f-9f7e-738aad203eb6`;
- Made and not used, since the user wants no gripping hands: a guardian
  (`01a2aaeb-70c4-74ec-9e0d-701c57696677`) and an altar figure
  (`01a2aaeb-86d8-7220-b000-b8f8bbf034de`).
- Concepts: `01a2aaea-74d6-7684-959f-aa0e0fbe2a20`,
  `01a2aaea-7ec3-727a-a0c1-5595a4f38f7e`,
  `01a2aaea-872e-745e-877f-ff7e387a03ff`,
  `01a2aaea-90ba-73a4-9c2a-28c3e69b0d0b`.

**The user's own models,** kept from the town, colours darkened by a
multiplier in the material (`TINTS` in `build_hub_models.py`):

- **Planting and farm goods** (ADR 0084): `hay-bale`, `hay-bales`, `herb-bundles`, `flower-box`, `topiary`. Made by the user in the Meshy app on 2026-12-09; raw files in the gitignored `assets/hub/source/tiles/new-models/`. The hay keeps Meshy's mesh. The other three have the full model's colour and normals baked onto the user's low-poly remesh (`low`): `herb-bundles` reduced to 8k triangles after the bake, `flower-box` to 10k, `topiary` 10.6k. A seventh, a clipped hedge, was taken out on 2026-12-25 at the user's word (too boxy).
- **Grain sacks** ([ADR 0086](../docs/decisions/0086-live-fire.md)): `grain-sack` (tied, upright, 0.85 m), `grain-sack-open` (open and spilling grain) and `grain-sacks` (a stack of three). Made by the user in the Meshy app on 2026-12-10; raw files in the gitignored `assets/hub/source/tiles/new-grain/`. Each is the full model's look baked onto the user's low-poly remesh and reduced to 5k, 6k and 8k triangles.
- **The well** (ADR 0086): `well`, made by the user in the Meshy app (4.2k triangles, kept as it came), raw file in `assets/hub/source/tiles/new-models/`.
- **The maple and the dummy**, below.

`assets/hub/models/maple-tree.glb`: the Realistic Cherry Maple, one in
each of the three beds ([ADR 0074](../docs/decisions/0074-maple-trees-in-the-planters.md)).
Made by the user in the Meshy web app from an image (7.6M triangles, 4K
colour); reduced to 64k triangles by meshoptimizer (gltfpack 1.3.0), given
new UVs, and its colour (2048 px) and normal map (1024 px) baked from the
full source in Blender Cycles; 8.5 m tall. SHA-256
`f787fa4cdff5007bbcbb6e77dd99d4c034c7875430d60aa1aa9734d2c9e259dd`. (The
user's Azure Night Tree stood there first and was rejected in game: too
small, and they did not like the blue.)

`assets/hub/models/training-dummy.glb`: the Wooden Training Dummy, drawn for
the hub world's training posts ([ADR 0075](../docs/decisions/0075-training-dummies-stand-still.md)).
Made by the user in the Meshy web app (24.5k triangles, 2K maps); reduced to
12k triangles by edge collapse in `scripts/hub/build_hub_models.py`, 2 m
tall, colour 1024 px, normal and baked occlusion 512 px. SHA-256
`c5d74648f85cfb27dc0b54ca96743393a3b20426eb2215962061a806854b971e`.

`assets/hub/models/mirror-of-unmaking.glb` and
`assets/hub/models/soul-forge.glb`: the hub's two stations
([ADR 0193](../docs/decisions/0193-hub-stations.md)), original pieces
generated with Meshy on 2026-12-24 from concepts the user approved.
Concepts by `nano-banana-pro`, image to image (9 credits each): the mirror
`01a2ab04-4461-7525-b5e6-62c25d8127a5`, the forge
`01a2ab04-4fb4-71d8-9942-ce8ea262f0ba`. Models by `meshy-7.1` with
`meshy-7` 4K PBR textures (30 credits each): the mirror
`01a2ab06-f778-737a-8bb4-829a05f80af9` (655k triangles), the forge
`01a2ab06-fd8f-719c-ba3f-b0b9889205c2` (1.35M). Reduced to 40k and 60k by edge
collapse in `scripts/hub/build_hub_models.py`; colour 4096 px, normal 2048,
metal and roughness 1024, baked occlusion 1024; the glass (flattened) and the
molten parts split off as materials of their own. The raw files are kept
outside the repository. SHA-256
`c64ba229936426611c1ae908bd8e87059f39c10eea700a238c01be59cdf49e96` and
`9b975a088f09f8bcb37a0321ac2e114d57efac7f07d88d00d70c87e7d95b362d`.
A first pair, 87 credits, was refused by the user (stone arms and hands held
both) and nothing of it is used: concepts
`01a2aae4-6373-730a-962a-6d1315df6242`,
`01a2aae4-72e5-75bc-a01d-1a8204e61e26` and
`01a2aae5-003a-7259-bbe8-6b3400188528`, models
`01a2aae5-084a-7523-b293-05529daae480` and
`01a2aae6-071b-7404-8199-b2d6e6993196`.

**Status:** in use for review; not yet accepted in the browser.

## The Drowned Cathedral (2026-12-27)

Texture sets of the arena map, in `arenas/drowned-cathedral/textures/`. The
pictures were made by the user with Google Gemini, on their own subscription,
on 2026-12-27, from written prompts without reference pictures; they are kept
outside the repository. `scripts/arenas/convert_cathedral_textures.py` derives
every file from them, and nothing else goes in:

| Files | From | What was done |
| --- | --- | --- |
| `drowned-floor.jpg`, `-normal`, `-data` | drowned-floor-1 | edges evened so it tiles, broad tone and mineral lines calmed; normals and roughness worked out from the colours, with drawn noise for the wet film |
| `drowned-window.jpg`, `-normal` | drowned-window-1 | cropped to the glass, light evened, the wall outside replaced by plain lead; normals from the lead lines |
| `bell-bronze.jpg`, `-normal`, `-data` | bell-bronze-3 | edges evened, reduced to three quarters; normals, roughness and metal from the colours |
| `bell-band.jpg`, `-normal`, `-data` | bell-band-1 | cropped between the two rims, edges evened left to right, one cut-off star tip painted out from the bronze beside it; normals, roughness and metal from the colours |
| `waterline.png` | decal-waterline-1 | six stains taken off their white, darkened for black stone, faded at the ends, a ruled pale line in two of them closed over |
| `weed.png` | weed-loose-1, weed-loose-3 | forty pieces cut off their magenta, its glow taken out of the colours, darkened, each in a cell of its own |

`arenas/drowned-cathedral/models/bell.glb` is built from code
(`scripts/arenas/cathedral_bell.py`): the bell in `bell-bronze` and
`bell-band`, the heaved floor round it in the floor model's own pictures
(`drowned-floor`, and the hub's `yard-ground` for mortar and rubble), with
`waterline` and `weed` on it.

## Procedural scenery textures (2026-12-01)

`assets/textures/scenery/*.jpg` (stone, masonry, cobbles, roof tiles, slate,
plaster, timber, planks and iron; a colour and a normal map each): the
painted texture sets of procedural stonework: the look-development
town's walls, and the hub models' iron, copper and gilt
([ADR 0066](../docs/decisions/0066-procedural-scenery.md)). Poly Haven
photoscans, CC0, filtered by `scripts/scenery/prepare_textures.py`; sources,
hashes and modifications are in
[textures/README.md](textures/README.md#scenery-sets-2026-12-01). The
geometry itself is original, generated by `crates/arena-client/src/scenery.rs`
(the lab town of `arena-proclab`).

- **Status:** in use for review; not yet accepted in the browser.

## Cursor (2026-12-17)

`assets/ui/cursor.png` (19 x 32) and `assets/ui/cursor@2x.png` (39 x 64, for
high-DPI screens): the game's mouse cursor, an ornate arrow with a glowing
crystal tip, gold filigree on dark stone and a ring of runes round its
handle. `web/src/styles/cursor-art.css` gives its click point, the crystal's
tip, and that of its states; the page uses no system cursor.

- **Generated** by the user with Google Gemini (Nano Banana 3) and supplied
  on 2026-12-17 as a 2048 x 2048 PNG with its own transparency. Gemini
  output carries Google's invisible SynthID watermark. AI assistance does
  not establish exclusive rights.
- **Master** (in the gitignored `assets/ui/source/`), SHA-256:
  `cursor.png` `bcdc1d6972ac995d98864c5bb3d1368d4a10b46cd265feb9db4018e6fdf8de0c`.
- **Prepared** by `scripts/prepare_ui_art.py`: turned 15 degrees clockwise
  (the user's request of 2026-12-18), cropped to the art (alpha above 8 of
  255), Lanczos downscale to 32 and 64 px tall, light unsharp
  mask, PNG. Colours as generated, not remapped to the palette.
- **States** (2026-12-25): `assets/ui/cursor-*.png` and their @2x doubles,
  made by `scripts/build_cursors.py` from the two files above. The edges of
  light and the marks (gauntlets, arrows, cross, caret, glint) are drawn by
  the script in palette colours; no generated or third-party art was added.
- **Status:** in use for review; not yet accepted in the browser.

## Window frame (2026-11-28)

`assets/ui/window-frame.webp`: the stone frame windows and dialogs wear, a
CSS 9-slice border (`web/src/styles/window-art.css` gives its slices).

- **Generated** by the user with Google Gemini on 2026-11-28 (model and plan
  not recorded) from the brief: a game UI window frame, polished black
  obsidian stone border with subtle antique gold inlay at the corners,
  empty centre, even front lighting, no text. Gemini output carries
  Google's invisible SynthID watermark. AI assistance does not establish
  exclusive rights. (A seamless obsidian surface texture from the same day
  was tried behind the windows and dropped at the user's request.)
- **Master** (1024² on opaque black, in the gitignored `assets/ui/source/`),
  SHA-256: `window-frame.png`
  `ea8f54551af6e9b6dc43dc476095b7e8bd7131141312247726e5319e330d5ea8`.
- **Replaced on 2026-12-23** by the user's second frame, of smooth polished
  stone with the same gold corners (supplied as a transparent 2048² PNG;
  tool, model and plan not recorded). Master, SHA-256:
  `window-frame-clean.png`
  `42b20e119e8b1e1fa411a84e58d804f9b69f39e1d8863dbc1c103f1308eb1779`.
  The first master is kept but no longer used.
- **Prepared** by `scripts/prepare_ui_art.py`: cropped, the band made solid,
  the stone's slow light and dark along the frame evened and its hue set to
  the interface's obsidian, 360 px square, WebP quality 96 with lossless
  alpha. The gold is as supplied. Its edges are stretched, not repeated.
- **Status:** in use for review; not yet accepted in the browser.

## Interface stone kit (2026-12-23)

`assets/ui/kit/*.webp`: 9-slice frames, panel stone, divider and bar texture
for the interface (ADR 0185); slices in `web/src/styles/kit-art.css`.

- **Generated** by the user with Google Gemini and supplied on 2026-12-23 as
  twelve JPEGs (model and plan not recorded), from prompts written with
  Claude for original black stone and antique gold pieces, with the window
  frame above as the style reference. AI assistance does not establish
  exclusive rights.
- **Scrollbars** (`scroll-*.webp`, 2026-12-23): made with Gemini by the user from prompts written for this kit, no reference picture. Masters `scrollbar.png` (SHA-256 `7ece5a9d15e0ef64caa31bd371880e1b7073b100129d6a50d6ee35b3e88e8a8f`) and `slider.png` (`8a17d3a9790612e6d8457445219ca8cde5cdd16ca43589604e306174ca89c0ca`), in the same folder. The handle's corner ornaments are left out: they would be under a pixel wide.
- **Masters** (in the gitignored `assets/ui/source/kit/`), SHA-256:
  - `bar-fill.jpeg`
    `31c2565e78976fd457dec40d6f44eb9db8134eb334b40da0885d0bbae7988302`
  - `button-disabled.jpeg` (not used)
    `2805ad695851a824c0abe5dab6a6215940ec462d6002ff0ac9e2548b64de6fb2`
  - `button-hover.jpeg`
    `dbec39a048ddc064be25b14e5bdf843c544094990e3341a847b5d6049ec16949`
  - `button-normal.jpeg`
    `c19590d16735d6f39b8f23ee584331d9404af44fc2730441f491688c8d54db71`
  - `button-pressed.jpeg` (not used)
    `5faec42d51c3a9f55b64f60470ab349a5784efdcb43ed644fb378db41de849c9`
  - `divider.jpeg`
    `9e02c66734113e78d17f8aa3b932a8037d37c76dec28e5b668df07052f99a5dd`
  - `input.jpeg`
    `46195807fc13f9f130bc7d9742bdbd5b75e30a40eaf20a7ad8433e84ffc6eff4`
  - `panel-stone.jpeg`
    `b9ccff66f47d04493b9d5affec2844a0256cdbe22e92748659437d06a90fd70d`
  - `slider-knob.jpeg`
    `a755de16eaa1dff80a0b91a9246d7a09739b41e29439efc1130b50cf6563eb12`
  - `slider-track.jpeg` (the user's `slider.jpeg`, 2026-12-23)
    `9a0feb98c17daa3828e650cdf6ae4fb224ca067915c4609cef1818880eedc1f2`
  - `slot.jpeg`
    `ef7cfdf9fa1c2dc9193e0c6500d293747066785938fb26916dbf3cee6ab33bac`
  - `tab-active.jpeg`
    `59c907ec29bf6929ed4e482e1ff353f357205f42929215c42a2371f9f768dd63`
  - `tab-icons.jpeg`
    `aefb02d9120964122cc0e41c99b745063755f431c3e80195959d7f9bf54bc708`
  - `tab-inactive.jpeg`
    `59540c5dd4183365261106c1ddb2817625c573c92ae15f9408390695fd3143f8`
  - `tooltip.jpeg`
    `64a328925c713c53a93e9d990a15bc2f8f22961065663fd3046ed46834e74665`
- **Prepared** by `scripts/prepare_ui_kit.py`: green keyed out and despilled,
  middles cleared, pressed and disabled buttons derived from the normal one,
  panel stone evened, tiled and toned to obsidian, button frames
  shrunk band by band so their gold is a whole pixel, `row.webp` the button
  frame with muted gold; twice the drawn size, WebP. The three tab masters
  (2026-12-23, Gemini, supplied by the user in place of two earlier ones) give
  the frames, the open tab's two stones and the five icons.
- **Status:** in use for review in the Inventory window; the look in the game
  is pending.

## Cast bar art (2026-11-28)

`assets/ui/cast-bar.webp`: the frame every cast bar wears (unit frames, the
separate player cast bar and nameplates), drawn as a CSS 9-slice border so
it stretches to any bar length; `web/src/features/unit-frames/cast-bar-art.css`
gives its slices.

- **Generated** by the user with Google Gemini on 2026-11-28 (model and plan
  not recorded), to match the unit frame art: an empty horizontal bar trough
  in black stone with an antique gold rim. Gemini output carries Google's
  invisible SynthID watermark. AI assistance does not establish exclusive
  rights.
- **Master** (1600 × 500 PNG on opaque black, in the gitignored
  `assets/ui/source/`), SHA-256:
  `cast-bar.png` `8af1a4f541ff6555293189857b4ab523833e91915191ad23882e5b787a752400`.
- **Prepared** by `scripts/prepare_ui_art.py`: the black ground made
  transparent (edges un-blended from black), cropped to the bar, the trough
  measured for the slices, Lanczos downscale to 800 px wide, WebP quality 90
  with lossless alpha. Colours as generated, not remapped to the palette.
- **Status:** in use for review; not yet accepted in the browser.

## Combat mark (2026-12-26)

`assets/ui/combat-mark.webp`: the crossed swords on a unit frame whose unit
is in combat ([ADR 0202](../docs/decisions/0202-unit-frame-parts-and-default-layout.md)).

- **Supplied** by the user on 2026-12-26; the tool that made it is not
  recorded. AI assistance does not establish exclusive rights.
- **Master** (1024 × 1024 PNG on opaque black, in the gitignored
  `assets/ui/source/`), SHA-256: `combat-mark.png`
  `f9171280cb0edd4daaff70de62e41a0bcbbc2f5ccd214b5cb6e3eb63c401fbdc`.
- **Prepared** by `scripts/prepare_ui_art.py combat_mark`: the black ground
  made transparent; the inside of the rim drawn 1.18 times larger with its
  steel and glow brighter, so the swords show at 34 px, and the stone ring
  narrower by as much; 104 px wide.
- **Status:** in use for review.

## Rites menu icon (2026-12-26)

`assets/ui/menu/rites.webp`: the scroll and quill on the menu bar, drawn by
code (`scripts/draw_menu_icons.py`) in the style of the other menu icons,
its bronze measured from `spells.webp`; no picture was copied or traced. It
replaces an outlined one of 2026-12-21. **Status:** in use for review.

## Unit frame art: dark stone (2026-11-29)

`assets/ui/unit-frame.webp`, `assets/ui/unit-frame-bare.webp` and the
pre-shrunk sizes in `assets/ui/frame/` (`unit-frame-<width>.webp` and
`unit-frame-bare-<width>.webp`, 272 to 840 px wide, named by the portrait
frame's width): the frame every unit frame wears, with and without its
round portrait socket, replacing the gold frame below (which stays in Git
history; its masters are kept, out of Git, in `assets/ui/source/gold/`).
`web/src/features/unit-frames/unit-frame-art.css` gives where each one's
plaque, socket and bar troughs sit.

- **Generated** by the user with Google Gemini (model and plan not
  recorded), as the earlier frames were, and supplied on 2026-11-28 as two
  images (the portrait frame and the frame without it): dark grey stone with
  bevelled troughs, plaque and portrait ring, no gold or gems. Gemini output
  carries Google's invisible SynthID watermark. AI assistance does not
  establish exclusive rights.
- **Masters** (1200 × 500 and 1000 × 400 PNGs on black, each on its own
  canvas, in the gitignored `assets/ui/source/`), SHA-256:
  `unit-frame.png` `ae84fb2bab78e6ea9e45744115b907eb64a85971ae2113e822d7d27257339dbc`,
  `unit-frame-bare.png` `68c9b1882610af1d2cf2411edfcc4effd6f06a8ec09fea6dbd21d95c32a79c9b`.
- **Prepared** by `scripts/prepare_ui_art.py`: the black ground made
  transparent, with dark cracks in the frame's edge kept opaque (openings up
  to 12 px are art, not ground); the troughs, plaque and socket measured by
  hand from brightness profiles (the stone is too dark for the flood fill);
  the bare frame scaled so its troughs are as tall as the portrait frame's;
  Lanczos downscale to 840 px wide with the portrait (bare 673 px), and the
  pre-shrunk sizes each lightly sharpened (unsharp mask 0.8 px, 60%); WebP
  quality 90 with lossless alpha. The page draws, per frame, the narrowest
  size at least as wide as the frame appears in device pixels. Colours as
  painted, not remapped to the palette.
- **Status:** accepted by the user in the browser on 2026-11-29.

## Unit frame art: gold (2026-11-28, replaced 2026-11-29)

`assets/ui/unit-frame.webp` and `assets/ui/unit-frame-bare.webp`: the frame
every unit frame wears, with and without its round portrait socket (a
per-frame layout setting; player and party frames as painted, target, focus
and opponent frames mirrored in CSS), with
`web/src/features/unit-frames/unit-frame-art.css` giving where each one's
plaque, socket and bar troughs sit.

- **Generated** by the user with Google Gemini on 2026-11-28 (model and plan
  not recorded), over several rounds the same day; the ones in use are the
  last portrait frame and a matching frame without the portrait. The brief
  asked for an original horizontal frame: black textured stone with antique
  gold trim and small faceted blue gems, an empty name plaque, two empty bar
  troughs, no dragons or brown, even lighting so it can be mirrored. Earlier
  rounds (dragons around a portrait ring, painted bar fills, opaque
  background; a longer frame with a thin resource trough; an oval ring) were
  replaced. Gemini output carries Google's invisible SynthID watermark. AI
  assistance does not establish exclusive rights.
- **Masters** (1024 × 426 PNGs on opaque black, the same frame with and
  without the portrait, kept out of Git in the gitignored
  `assets/ui/source/`), SHA-256:
  `unit-frame.png` `4ca9611284b906f8227a5ca8147f24f9c7d8926952e7d14c5c86d70758c2add0`,
  `unit-frame-bare.png` `25fc6a407ad6b0eaf5754503015ad9c2c47ae6053c7a0a39542ab1a01b80cf8b`.
- **Prepared** by `scripts/prepare_ui_art.py`: the black ground made
  transparent (edges un-blended from black), each frame cropped to itself
  and its troughs, plaque and socket measured (the live bars are drawn on
  top, sized to the troughs), Lanczos downscale to 840 px wide with the
  portrait (the bare frame at the same density, 621 px), WebP quality 90 with
  lossless alpha. Colours are as generated (antique gold, near-black stone,
  blue gems), not remapped to the palette's swatches; the palette rule for
  painted textures applies before this ships.
- **Status:** in use for review; the user has not yet accepted it in the
  browser ([ADR 0052](../docs/decisions/0052-art-scope-and-quality-bar.md)).

## Item icons: dyes and banners (2026-12-21)

`assets/icons/items/{dye-ash-grey,dye-sandstone,dye-moss,dye-rust,dye-cerulean,dye-ember,dye-teal,dye-arcane-violet,dye-gilded,banner-plain-pennant,banner-twin-spears,banner-black-stone,banner-griffin}-{128,256}.webp`:
the icons of all 13 physical items the bags hold ([ADR 0153](../docs/decisions/0153-inventory-tabs-bags-and-character-window.md)),
listed in `assets/icons/items.json`. Each dye is the same small stoppered
glass flask in its own colour, so the nine read as one family; each banner
is its own cloth on a dark iron crossbar or pole.

- **Made with** Meshy's image-to-image, model `nano-banana-2-1` (4 credits
  an image, **52 credits** for the 13), on the user's Meshy account at the
  user's request (a budget of 120 credits), through the Meshy MCP server
  (`meshy_image_to_image`), one square (1:1) image per call, by Claude on
  2026-12-21. Image-to-image rather than text-to-image so the three style
  references could be sent, at the same price: `test/clout.jpg`,
  `test/blight.jpg` and `shared/break-free.jpg` from
  `assets/icons/source/`, as for the class icons. Meshy returns 1024 px PNG;
  each was saved as a JPEG master (quality 95).
- **Every prompt** was the spell icon brief's template (docs/ART-PRODUCTION.md,
  "Spell icons") with "inventory item icon" for "ability icon", one object
  "shown whole and not cropped", "no hands" added, and the emblem's ground:
  "Square game inventory item icon, a hand-painted stylized fantasy digital
  painting with visible painterly brushwork, like a painted action-bar
  icon. One clear object, centred, filling about three quarters of the
  square, shown whole and not cropped, with a bold readable silhouette and
  strong light-against-dark contrast so it still reads as a tiny 40 pixel
  thumbnail. Outside the object's own colour, use only cool blue-black,
  slate grey stone and iron, and the background colour named below. No
  text, no letters, no numbers, no runes, no symbols that look like
  writing, no border, no frame, no ring, no circle, no circular halo, no
  badge, no UI elements, no watermark, no characters or faces, no hands, no
  wood, no leather. An original design, not taken from any existing game.
  Subject: {subject}. Colour: {colour}. Background: a near-black cool
  blue-black night wash, filling the whole square edge to edge, darkest
  toward the corners, soft mottled brush texture, no shapes or objects in
  it. Match only the painting style, brushwork, lighting and full-bleed
  framing of the reference icons; paint the new subject above, not theirs."
  - Every dye's subject: "a small squat stoppered glass flask of dye, a
    rounded glass belly on a short neck with a dark iron stopper and a thin
    iron wire round the neck, standing upright, three quarters full of thick
    swirling liquid pigment, a bright highlight on the glass, a single drop
    of the dye running down the outside of the glass". Colours: Ash Grey
    "the pigment a pale silvery ash grey with lighter swirls, the glass lit
    brightly from above so it parts clearly from the dark ground";
    Sandstone "a warm pale sandstone ochre, light and dusty, not dark
    brown"; Moss "a deep rich moss green with lighter green swirls"; Rust
    "a deep rust orange-red with darker swirls"; Cerulean "a bright
    saturated cerulean sky blue with paler swirls"; Ember "a glowing ember
    orange, faintly lit from within like hot coals, small bright sparks in
    it"; Teal "a deep saturated teal green-blue with paler swirls"; Arcane
    Violet "a luminous arcane violet glowing softly from within, a few tiny
    bright violet motes rising from the stopper"; Gilded "liquid molten
    gold, shining and reflective, bright gold highlights, a faint golden
    shimmer" (each "the pigment ...").
  - Plain Pennant: "a plain long triangular cloth pennant hanging and
    fluttering from a short dark iron pole held diagonally, the cloth plain
    and undecorated with a few soft folds"; "plain undyed pale grey linen
    cloth lit softly from above, nothing painted on it".
  - Twin Spears Banner: "a rectangular cloth war banner hanging from a dark
    iron crossbar with a forked swallowtail lower edge, two crossed spears
    emblazoned on the cloth as a simple bold emblem"; "deep teal cloth with
    the two crossed spears in bright silver-white".
  - Black Stone Banner: "a rectangular cloth banner hanging from a dark
    iron crossbar with a pointed lower edge, a single squared block of
    black stone emblazoned on the cloth as a bold emblem, outlined in
    silver thread"; "black cloth with silver thread and a faint cold blue
    sheen, the silver outlines bright against the black".
  - Griffin Banner: "a tall rectangular cloth war banner hanging from a
    dark iron crossbar with a tattered swallowtail lower edge, a rearing
    griffin emblazoned on the cloth as a bold heraldic silhouette, wings
    raised"; "deep royal violet cloth with the griffin embroidered in
    bright shining gold thread, gold tassels at the crossbar ends".
- **Remade:** none; all 13 are first takes. Meshy refused none.
- **Meshy task ids** (image-to-image):
  `dye-moss` `01a2981f-63dc-7499-ac3c-af7aa11d06cc`,
  `dye-ash-grey` `01a2981f-e703-7148-822d-f52813effb02`,
  `dye-sandstone` `01a2981f-f95c-726f-a8e7-37b52ab88ed6`,
  `dye-rust` `01a29820-0b81-7490-973c-41cc3f03efb9`,
  `dye-cerulean` `01a29820-1e12-7759-80ea-92d244c0bdce`,
  `dye-ember` `01a29820-309f-716e-8c98-8471aaca58a4`,
  `dye-teal` `01a29820-42f2-7476-926a-81e980f1e401`,
  `dye-arcane-violet` `01a29820-55e9-725e-9629-454f3eadef89`,
  `dye-gilded` `01a29820-68b2-76cf-a148-d106638a93a7`,
  `banner-plain-pennant` `01a29820-79d8-72fe-b801-84dfdd5d33a9`,
  `banner-twin-spears` `01a29820-8b7c-74f7-b618-1bafbca71746`,
  `banner-black-stone` `01a29820-9d3c-772d-912b-e68c44f6c35a`,
  `banner-griffin` `01a29820-ae97-71d7-9c09-5da61964287d`.
- Claude looked at each master against the icon brief's rejection
  checklist and on a 256 px and a 40 px contact sheet: no text, frame,
  ring or face; the Plain Pennant came out a square flag rather than a
  triangle, and the Black Stone Banner's stone block reads as a framed
  square, both kept. `nano-banana` models are Google's Gemini image models,
  so the output probably carries Google's invisible SynthID watermark (not
  checked). AI assistance does not establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/items/`,
  all 1024² JPEG:
  `banner-black-stone.jpg` `607e86bc484ef5e1351f2795702ea8810671440b580e3e9a6aa3b55ded360ae3`,
  `banner-griffin.jpg` `a6c270cf06ff80d09231fc86dcc2a4b369c626b3e4422038dafd6c07109f1263`,
  `banner-plain-pennant.jpg` `46a52662371ff365e55431db784b7893b7f32a4fb77a4a1d87305ab4ac6dbb94`,
  `banner-twin-spears.jpg` `51b9035d83afe67a7c286975723a3e0ad22c28368755c852ba8ab4a42953a77a`,
  `dye-arcane-violet.jpg` `ef8f730a22a6192862784e0116d1ff63bc12b7bc826b9ea3756300bcbf745e06`,
  `dye-ash-grey.jpg` `c2e74112413b9557a4abbf07a38a8be2be44cc597d908bac72b0a19e3772f09a`,
  `dye-cerulean.jpg` `27547d9a1748815bb3618065f6e2399e828c80c1603ccdc40c98e68cd1444493`,
  `dye-ember.jpg` `5b055dfa58f9fa6101e7f31ff96644a2c5abb2b6cef495f8e5517983ed873d0b`,
  `dye-gilded.jpg` `d205e467ad0cc4d19d4649672badccfa7cca2d7e8693e54c9f0dd3497620d2b3`,
  `dye-moss.jpg` `39a1219f6b80b4d8c3973a8ad7fadbf824cc48cf6dd11e6afdb868450fe525db`,
  `dye-rust.jpg` `21c6b4c95eb3a574225d9b4cbab6875a5bc04a37a2bc07df1dce4c674007b84f`,
  `dye-sandstone.jpg` `632f5a7f42553bddc39294dfa6715933095867770748d37eb6ff31e7d1726fe0`,
  `dye-teal.jpg` `ab790acf3f15e4a97d9aab340f7eca1ded6a373daa6574cbd431ef0a26ba51e3`.
- **Prepared** by `scripts/prepare_icons.py --manifest assets/icons/items.json
  --out assets/icons/items` (the spell icons' script, full-bleed framing,
  black lifted to `night-1`): 128 and 256 px WebP, 196 KB for all 26.
- **Status:** shown in the bags and the Collection tab, pending the user's
  look (docs/UI-REVIEW.md).

## Riftcaller icons (2026-12-17)

`assets/icons/spells/{riftcaller-rift-bolt,score-the-air,sundering-lance,seam-collapse,seamrend,ashfall-breach,fold-shut,unthread,pocket-fold,elsewhere,soundless-rift,stretched-mile,repulse-seam,misplace,interstice,warp-mantle,reknit,stepthrough,frictionless,pare-away,crossing-seam,bent-haven,restless-space,brimming,riftcaller-emblem}-{128,256}.webp`:
all 25 of the Riftcaller's icons (its 22 abilities, Rift Bolt, its basic
spell, among them; the passives Restless Space and Brimming; and the class
emblem), so **25 of 25 are painted and none are pending**; Break Free is
shared and already painted. The Riftcaller has no weapon, so there is no
separate attack icon; `riftcaller-rift-bolt` is a new icon apart from the
old test class's `rift-bolt`, which it does not reuse. All 25 were made
with Meshy's image-to-image, not with `agy` or the Gemini web app, from
one prompt per icon written for the set (a hanging seam of light in 8 of
the 25, each in its own composition; rifts cold white-blue with violet only
inside a Tear, the arcane fire ember-orange, never tan or brown; no
figures: what the kit moves or holds is an object, a sword, a boot, a
flagstone; the emblem is the knife that cuts the air open).

- **Every prompt** was the brief's template, word for word as for the
  Necromancer and the PlagueDoctor ("Square game ability icon, a
  hand-painted stylized fantasy digital painting with visible painterly
  brushwork, ... No text, no letters, no numbers, no runes, ... no border,
  no frame, no ring, no circle, no circular halo, no badge, no UI elements,
  no watermark, no characters or faces, no brown, no wood, no leather. ...
  Background: ... filling the whole square edge to edge, darkest toward the
  corners, soft mottled brush texture, no shapes or objects in it. Match
  only the painting style, brushwork, lighting and full-bleed framing of
  the reference icons; paint the new subject above, not theirs."), sent
  with the same three style references as the other classes' icons
  (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with
  (subject; light; ground):
  - Rift Bolt (basic spell): a short narrow slit of light cut in the dark
    air at the lower left, a single compact bolt of fire shooting out of it
    toward the upper right, white-hot at its blunt rounded head and trailing
    a long tail of sparks, not an arrow and no arrowhead; a white-hot bolt
    with ember-orange flame and sparks out of a cold white-blue slit, never
    tan or brown; deep crimson (damage).
  - Score the Air: a single tall jagged seam of light hanging upright in
    empty air, freshly scratched open from top to bottom like a cut in dark
    glass, its ragged edges parting a little to show a glow inside, a few
    sparks still falling from its lower tip; cold white-blue light along the
    seam's edges, a violet glow inside it and a few ember-orange sparks,
    never tan or brown; deep crimson.
  - Sundering Lance: a long straight lance of folded space thrusting
    diagonally from the lower left to the upper right, shown whole and not
    cropped, its shaft made of thin layered translucent folds like stacked
    panes of glass, its long tapering point burning with fire, not an
    arrowhead, a long bright crack splitting the dark air behind it; cold
    white-blue folds and an ember-orange burning point, never tan or brown;
    deep crimson.
  - Seam Collapse: two hanging seams of light, one on the left and one on
    the right, bending inward toward each other and collapsing into one
    blazing point of fire in the centre, loose stone chips and dust dragged
    along behind them in two curving streams, uneven, not symmetrical and
    not a star; white-blue seams collapsing into a blazing white and
    ember-orange point, never tan or brown; deep crimson.
  - Seamrend: a tall jagged slab of black volcanic glass standing upright,
    split through by bright branching seams, light bursting out through the
    cracks as if it is about to break apart, small shards lifting off its
    edges; brilliant white light edged with ember fire pouring through the
    seams, never tan or brown; deep crimson.
  - Ashfall Breach: a long ragged rift torn open horizontally across the top
    of the square, raining a heavy downpour of glowing fire and ash in
    slanting streaks onto cracked dark flagstones below, the stones scorched
    where it lands; white-blue edges on the rift and ember-orange and amber
    fire and ash, bright saturated colours, never tan or brown; deep
    crimson.
  - Fold Shut: three long curved folds of space snapping shut around a ball
    of fire from the left, the right and below, like the petals of a bud
    closing hard, seen from the side, the fire squeezed and squirting out in
    jets between the folds; cold white-blue folds and white-hot ember fire
    squirting between them, never tan or brown; deep crimson.
  - Unthread: a single glowing thread being pulled taut out of a tangled
    knot of pale spell light toward the upper right, the knot unravelling
    into loose wavy strands that fade as they come free, no loops or rings,
    plain light with no writing or symbols in it; a bright white-blue thread
    and pale blue strands fading to sparks; deep violet (crowd control).
  - Pocket Fold: a small square of glowing space folded shut like a packet,
    its four corners folded in over its middle, seen tilted at an angle as a
    solid folded object and not a frame or border, bright creases along the
    folds, a trapped glow pulsing out through the seams; cold white-blue
    light in the creases and a trapped ember-orange glow, never tan or
    brown; deep violet.
  - Elsewhere: a steel longsword hanging level in mid-air, never upright,
    its hilt end solid and sharp on the left, the rest of the blade fading
    toward the right into a translucent shimmer and drifting motes as if
    half out of the world, its far end gone; a faint pale white-blue shimmer
    and drifting white motes; deep violet.
  - Soundless Rift: a curved war horn of dark iron blasting from the lower
    left toward the upper right, its blast of sound shown as streaming
    streaks of pale light that are swallowed into a thin upright seam of
    light hanging just in front of its mouth, nothing coming out past the
    seam, the horn all iron and never bone; pale streaks of sound vanishing
    into a cold white-blue seam; deep violet.
  - Stretched Mile: seen from low down, a narrow path of dark flagstones
    running away from the viewer toward a tiny distant point near the top
    edge, its stones drawn out impossibly long and thin as if stretched,
    light glowing in the long seams between them; cold white-blue light in
    the stretched seams; deep violet.
  - Repulse Seam: a bright burst of space blasting outward from a point in
    the lower centre, hurling three heavy chunks of dark stone up and away
    in different directions, uneven, each chunk with a short streak behind
    it, a spray of dust flung outward, not a ring and not a star; a
    white-blue burst and white-blue streaks behind the chunks; deep violet.
  - Misplace: an empty iron armoured boot dropping out of a short upright
    seam of light that hangs just above dark flagstones, landing hard, two
    short spikes of light driven into the stone on either side of it pinning
    it in place; a cold white-blue seam and pinning spikes and a bright
    white flash where it lands; deep violet.
  - Interstice: two tall slabs of night-black stone standing close side by
    side like the walls of a narrow crevice, a calm soft light filling the
    thin upright gap between them, a few sparks bursting harmlessly on the
    slabs' outer faces; a bright calm white-blue glow in the gap and small
    ember-orange sparks outside, never tan or brown; dark slate blue-grey
    (defensive).
  - Warp Mantle: a tall curved sheet of rippling clear warped space standing
    upright like heat haze given form, the dark flagstones seen through it
    bent and distorted, three bolts of fire striking it from the right and
    bending sharply aside along its curve; a pale white-blue shimmer along
    the warped sheet and ember-orange bolts bending away, never tan or
    brown; dark slate blue-grey.
  - Reknit: a torn sheet of glowing light hanging in the air, its ragged
    edges knitting themselves back together, fine bright threads of light
    weaving across the gap from the bottom up and pulling it shut, the
    closed lower part glowing soft and whole, the open upper part still
    ragged; bright white-blue threads and a soft white glow where it has
    closed; dark slate blue-grey.
  - Stepthrough: a tall upright seam of light hanging in the air on the
    right, slightly open, a glimpse of pale distant stone visible through
    it, a long rushing streak of light sweeping in from the lower left and
    vanishing into it; a brilliant white-blue seam and a white motion
    streak; deep teal (mobility).
  - Frictionless: a thin flat shard of cold light shaped like a skate blade,
    gliding fast across dark flagstones from left to right, its underside
    throwing up a fine spray of sparks, long smooth straight streaks behind
    it and no marks on the stone; brilliant white-blue light and white
    sparks; deep teal.
  - Pare Away: a thin curved blade of light paring a long curling strip off
    the face of a translucent pane of silver-white protective ward, the
    peeled strip curling away like rind and crumbling into sparks, plain
    light with no writing or symbols in it; a white-blue blade with an
    ember-orange edge and silver-white ward fragments, never tan or brown;
    deep royal blue (team utility).
  - Crossing Seam: two comets of light passing each other through a single
    upright seam of light in the centre, one white-blue and one
    ember-orange, moving in opposite directions along an S-shaped path, each
    coming out where the other went in, never crossing in an X; a white-blue
    comet and an ember-orange comet and a white seam, never tan or brown;
    deep royal blue.
  - Bent Haven: a broad sheet of bent clear space arching low over dark
    flagstones like an irregular tent canopy, not a dome and not round, fire
    and sparks raining from above and sliding off its surface, a calm soft
    light on the stones beneath it; a white-blue shimmer on the canopy,
    ember-orange sparks sliding off it and a soft white glow below, never
    tan or brown; deep royal blue.
  - Restless Space (passive): a cracked dark flagstone torn up out of the
    floor and tumbling in mid-air, tilted at a steep angle, a stream of
    small bright motes shedding off its trailing edge and swirling up toward
    the upper corner; bright ember-orange motes and a thin white-blue streak
    along the stone's path, never tan or brown; deep crimson.
  - Brimming (passive): a small jagged shard of cold rift light floating in
    the dark, overcharged and cracking, spitting jagged forks of lightning
    off its edges unevenly in every direction, lopsided, not symmetrical and
    not a star, sparks spraying; a white-blue shard spitting ember-orange
    lightning and sparks, never tan or brown; deep crimson.
  - The emblem `riftcaller-emblem`: a slender curved knife of pale steel
    with a plain iron grip and no crossguard, floating point up on a slant,
    its edge glowing, a thin seam of light trailing from its point where it
    has just cut the air open, as a proud class emblem; cold white-blue
    light along the edge and the seam, with a thin ember-orange rim, never
    tan or brown; near-black cool blue-black night (the emblem ground).
- **Generated** by Claude on 2026-12-17 with Meshy's image-to-image, model
  `nano-banana-2-1` (4 credits an image, 100 credits for the 25), on the
  user's Meshy account at the user's request, through the Meshy MCP server
  (`meshy_image_to_image`), which calls the same API as the PlagueDoctor's
  batch script. One square (1:1) image per call, each sent with the three
  references above as separate images. Meshy returns PNG; each was saved
  as a JPEG master (quality 95).
- **Remade:** none; all 25 are first takes.
- **Meshy task ids** (image-to-image) of all 25:
  `riftcaller-rift-bolt` `01a28282-8967-74db-936a-670512a62216`,
  `score-the-air` `01a28282-9b16-7569-975f-bba93a05469f`,
  `sundering-lance` `01a28282-ad69-757b-b80e-09b0703b915c`,
  `seam-collapse` `01a28282-bf62-762a-9c10-d9316427a1ea`,
  `seamrend` `01a28282-cff5-7253-86b5-c3f4a98bb0dd`,
  `ashfall-breach` `01a28283-bbf9-74a0-b65a-da83c140c83f`,
  `fold-shut` `01a28283-cd8a-7537-a60a-e2e75f1c7cb1`,
  `unthread` `01a28284-02b1-711d-99d1-313b8740369a`,
  `pocket-fold` `01a28284-14a6-7433-b29d-fe483f93adc8`,
  `elsewhere` `01a28284-2572-7525-84e1-c89003965c95`,
  `soundless-rift` `01a28285-5268-75e3-b845-92b0a6f3e93a`,
  `stretched-mile` `01a28285-63b9-72b4-ac9c-4e872054dfb1`,
  `repulse-seam` `01a28285-7575-7174-b5d4-db93e25f00d5`,
  `misplace` `01a28285-86dd-70d9-b129-ecc91f620ac7`,
  `interstice` `01a28285-98d7-72b4-8c68-e0eaece85c22`,
  `warp-mantle` `01a28285-aad4-704b-ad86-d817d3c008ee`,
  `reknit` `01a28285-bc02-7420-84b4-31d229e25dc7`,
  `stepthrough` `01a28285-d5e3-70b0-b4de-fc69f81a0fec`,
  `frictionless` `01a28285-e757-71c4-84f4-793f12633c00`,
  `pare-away` `01a28285-f91e-7783-b303-e0205296df61`,
  `crossing-seam` `01a28286-0b19-75f3-a2ee-8f7f4ec387be`,
  `bent-haven` `01a28286-1cd8-7542-b505-8bbe9b12a156`,
  `restless-space` `01a28283-df6e-75a4-8bb5-a8757d73ec86`,
  `brimming` `01a28283-f119-76fd-97cf-eda0bc3afe58`,
  `riftcaller-emblem` `01a28286-2e44-76fa-a502-ee39d06fe612`.
- Claude looked at each master against the rejection checklist and the
  prompt list's watch list (ember drifting to tan or brown; Rift Bolt
  reading as an arrow or as the old test icon; Seam Collapse, Repulse Seam
  and Brimming bursting as a symmetric star; Bent Haven becoming a round
  dome or a halo; Pocket Fold reading as a frame or an envelope with marks
  on it; Elsewhere's sword standing upright like a cross; Unthread's
  strands closing into rings; white-blue light losing its value contrast
  on the royal blue ground at 40 px), and on a 128/40 px contact sheet.
  `nano-banana` models are Google's Gemini image models, so the output
  probably carries Google's invisible SynthID watermark (not checked). AI
  assistance does not establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/riftcaller/`,
  all 1024² JPEG:
  `riftcaller-rift-bolt.jpg` `4c9beda3d762bc013d07ab4fdef414a2bd608ce4ac9facd50a222b527ffa0123`,
  `score-the-air.jpg` `287f88acc663f16b41163589fad823d1cc1ae5abe12c4084fb53020c7ee25e49`,
  `sundering-lance.jpg` `4affba832d980f97e36c4a9a4e32b4512b25aa648505b2cca8f4eb3ad8974999`,
  `seam-collapse.jpg` `e5b61b5a6864e0e733808d765482a6fc361b8893de3d458154841aeef959e986`,
  `seamrend.jpg` `f484796b996357352e582161c8bdeda5162bcdd008c1766ac0ab6842a705c867`,
  `ashfall-breach.jpg` `2923c352cdcd7af3f927676bc18de06fb0ed35ef2f98051f08a0a342c4cff552`,
  `fold-shut.jpg` `d670c0be65a28307ac800641967f276268cb70a89d8491616ca89563e078cbe1`,
  `unthread.jpg` `8505a5f1790558d20cac429409dac27f5dcb384ba91ff665295837a57abbd973`,
  `pocket-fold.jpg` `b5fa05622bf8b7d70a6379b4228fdb562008baead5bd586ebf906d08d128eb01`,
  `elsewhere.jpg` `92a1f59b4e41038e9730da82b04eae7050576f9895c36278258544d1405c167b`,
  `soundless-rift.jpg` `514a470cb0ec4fb937a5114962b6ab0fba0f2975b953952180b7545e435cbb32`,
  `stretched-mile.jpg` `a0ea23014e8a1bd0d45b13d0b2a0947fe97a14ef381d60c29a5eb336e7d35868`,
  `repulse-seam.jpg` `a62f3e9a68c0725d20011f0f9cb9c8a49e92170f5551c2467f32484c01e5c587`,
  `misplace.jpg` `e153aae7705f20d2d922c789390e02f1146c664179d9298df2dfa6a4915fd596`,
  `interstice.jpg` `63857349413c5399c0e63e124eefcc6eff7b4c9bfb0d2ca5f0d5b545164fdcb3`,
  `warp-mantle.jpg` `e7965808e73a076d5a0adabadb7c6415df7693c1fa00085b4f003bfdbbaa6d9e`,
  `reknit.jpg` `d8bcfc402d285f6f44ea4c1b934cbf0f988f64777dfc1848c20153364c4d413d`,
  `stepthrough.jpg` `0c43f574d19307bb01acbf7333242fc103fba328526fdf79ca5777356d75f8c5`,
  `frictionless.jpg` `307c885232d020663fdb18d8ac1370b36404797f46140f319ac70475c4b4106d`,
  `pare-away.jpg` `b01d4a4adafa043cbc2945314e92a2d26ed5270e93d7098fc50c5952ef2646af`,
  `crossing-seam.jpg` `706a8b9c02590c9a607a984ac84b1c501f96df3698abed8c0ca34969616d4534`,
  `bent-haven.jpg` `6e9f28ed1e92d7a4270b1f4b90cc4f641025cd0d08a1d1129991d9e9b59b4615`,
  `restless-space.jpg` `35891adcd0b47d0245fb1154e8504c679ff22833d7b79a13a2f867216a718ed0`,
  `brimming.jpg` `0ed6d6a1a0b32143113d25e3a662d17be93b624270fd3db4c7d4ad601a49616e`,
  `riftcaller-emblem.jpg` `9e3d467381c51508891421c71a155d43042ffddd7df3b790ce1ce81cca85e080`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** every icon paints its own ability's subject.
  Seen on the 128/40 px sheet: **Fold Shut**'s three folds came out as
  curved iron plates closing into an egg-like oval around the fire, not
  folds of clear space; **Unthread** adds an iron gauntlet holding the
  knot, and the knot's strands loop (its prompt says no loops or rings);
  **Pocket Fold**'s iron packet with its four folded corners may read as
  an envelope (no marks on it); **Repulse Seam**'s burst is spiky, near a
  star at 40 px, though the three chunks fly unevenly; **Misplace**'s boot
  stamps down between its pinning spikes with no seam of light above it;
  **Reknit**'s torn sheet of light knitting shut may read as a pale
  garment; **Crossing Seam**'s two comets curl around the seam in an S
  that comes near a ring at 40 px; **Warp Mantle**'s pane has a bright
  rim; **Sundering Lance**'s butt runs off the lower left edge (its prompt
  says not cropped); **Elsewhere**'s sword and **Score the Air**'s seam are
  slim at 40 px; the emblem's knife has a broad, cracked blade and a plain
  black grip, plainer than a proud emblem. No ember drifted to tan or
  brown, Rift Bolt is a fireball and not an arrow, Elsewhere's sword lies
  level and Bent Haven is a low tent, not a dome. All accepted as they
  are, pending the user's review.
## Bloodbinder icons (2026-12-17)

`assets/icons/spells/{vital-offering,crimson-font,red-wellspring,communion-of-blood,clotting-ward,opened-artery,vein-hook,bursting-vessels,curdle,heartseize,bloodless-swoon,vertigo-bloom,leaden-veins,congealing-pool,ichor-carapace,coagulant-skin,reclaim-the-spilled,threadwalk,quickened-pulse,thinned-blood,shoulder-the-wound,kinbond,exchanged-hearts,lifeprice,bled-thin,bloodbinder-emblem}-{128,256}.webp`:
all 26 of the Bloodbinder's icons (its 23 abilities, Vein Hook, its basic
spell, among them; the passives Lifeprice and Bled Thin; and the class
emblem), so **26 of 26 are painted and none are pending**; Break Free is
shared and already painted. The Bloodbinder has no weapon, so there is no
separate attack icon. All 26 were made with Meshy's image-to-image, not
with `agy` or the Gemini web app, from one prompt per icon written for the
set (no gore: no wet blood, wounds, flesh, organs or faces, its life drawn
as luminous crimson light in glass, crystal and thread; threads in 5 of the
26, heart-shaped crystals in 3, always the plain symbol shape and never an
organ; crimson and dark garnet with bone-white cores, never gold or
orange).

- **Every prompt** was the brief's template, word for word as for the
  PlagueDoctor ("Square game ability icon, a hand-painted stylized fantasy
  digital painting with visible painterly brushwork, ... No text, no
  letters, no numbers, no runes, ... no border, no frame, no ring, no
  circle, no circular halo, no badge, no UI elements, no watermark, no
  characters or faces, no brown, no wood, no leather. ... Background: ...
  filling the whole square edge to edge, darkest toward the corners, soft
  mottled brush texture, no shapes or objects in it. Match only the
  painting style, brushwork, lighting and full-bleed framing of the
  reference icons; paint the new subject above, not theirs."), sent with
  the same three style references as the other classes' icons
  (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with
  (subject; light; ground):
  - Vein Hook (basic spell): a single curved barbed hook of glowing crimson
    glass, like a large fishhook, shown whole and not cropped, being yanked
    back toward the lower left on the end of a taut thin crimson thread, a
    stream of small bright motes of crimson light pulled along behind it out
    of the dark, its barb a smooth hook and not an arrowhead; glowing
    crimson glass with a bone-white core along the hook and thread, never
    orange, never brown; deep crimson (damage).
  - Bursting Vessels: a branching tree of thin dark glass tubes, like veins
    made of glass, spreading up from the lower left corner, the largest tube
    bursting apart at the centre of the square in a violent spray of glass
    shards and luminous crimson droplets of light, the broken ends still
    dripping slow drops of light, no flesh; a bone-white flash at the burst
    fading to bright scarlet and dark garnet droplets, never orange, never
    brown; deep crimson.
  - Curdle: a falling stream of luminous crimson liquid light pouring down
    from the top edge, thickening halfway down into a lumpy dark garnet clot
    that chokes it off, the stream below the clot broken into a few heavy
    separate clots hanging still in the air, the light above the clot
    backing up and bulging, no writing or symbols; bright crimson light
    above the clot turning dull dark garnet in the clots, never orange,
    never brown; deep violet (crowd control).
  - Heartseize: a faceted heart-shaped crystal of glowing crimson glass, the
    simple heart symbol shape and not an organ, gripped from below by five
    long curved talons of dark red mist that close tightly around it like a
    grasp, no hand or arm shown, white cracks spreading through the crystal
    where the talons squeeze, its glow stuttering; a crimson glow inside the
    crystal with white cracks and dark garnet mist, never orange, never
    brown; deep violet.
  - Bloodless Swoon: a single long-stemmed flower with a tight cup of
    petals, drooping limply over to the right as if fainting, whole from its
    stem to its bowed head and not cropped, its petals drained of colour,
    deep crimson only at the very base and fading to pale ashen grey at the
    tips, a faint wisp of red mist rising off it and thinning away; a faint
    fading crimson glow at the petal bases and a thin wisp of pale rose
    mist, never orange, never brown; deep violet.
  - Vertigo Bloom: a sudden bloom of fine crimson mist bursting outward from
    one point at the centre, curling into uneven eddies that twist off in
    different directions like a dizzy spin, three long curling plumes flung
    out toward the edges, the whole bloom tilted and lopsided, not a ring,
    not a spiral and not a star; a bright bone-white core fading through
    crimson to dark garnet in the mist, never orange, never brown; deep
    violet.
  - Leaden Veins: a heavy branching tracery of dull lead-grey metal veins,
    like a branching vein tree cast in lead, hanging down from the top edge
    and sagging under its own weight, thick and swollen, pale silver
    highlights along the metal, a dim crimson light pulsing sluggishly
    inside it, heavy drops of molten lead falling slowly from its lowest
    tips; a dim, slow crimson glow inside the lead-grey veins, never orange,
    never brown; deep violet.
  - Congealing Pool: an empty dark iron armoured boot, no leg inside, stuck
    ankle-deep in an irregular spill of thick glossy crimson-black liquid on
    dark flagstones, seen from the side at a low angle, sticky glistening
    strands stretching up from the spill and clinging to the boot's sides,
    the boot tilted forward as if trying to lift and held fast, the spill
    irregular and never round; a deep crimson sheen on the glossy spill with
    bone-white highlights on the sticky strands, never orange, never brown;
    deep violet.
  - Ichor Carapace: a tall closed cocoon-shaped shell of overlapping
    black-red volcanic glass plates, standing upright on dark stone and
    sealed, nothing visible inside, its glossy plates cracked along jagged
    seams that glow from within, a steel blade glancing off its side in
    bone-white sparks; crimson light glowing in the seams and bone-white
    highlights on the glass, never orange, never brown; dark slate blue-grey
    (defensive).
  - Coagulant Skin: an empty dark iron pauldron of shoulder armour, no arm
    or body inside, seen from the front left at a slight angle, crusted over
    with thick glossy plates of dark garnet crystal that are still hardening
    at their edges, a sword edge glancing off the plates in a spray of
    bone-white sparks; a crimson glow at the hardening plate edges and
    bone-white sparks, never orange, never brown; dark slate blue-grey.
  - Reclaim the Spilled: dozens of small droplets of crimson light lifting
    off a spatter of drops on dark flagstones and streaming upward in a
    single twisting column, like rain falling in reverse, gathering at the
    top of the column into one bright swirl of light; crimson droplets
    brightening as they rise into a bone-white-cored swirl, never orange,
    never brown; dark slate blue-grey.
  - Threadwalk: a single taut crimson thread stretched straight across the
    square from the lower left corner to the upper right corner, a bright
    streak of crimson light racing along it toward the upper right like a
    shooting bead, a long blur of motion and scattered motes trailing behind
    it, the thread fraying into wisps at the lower left where the streak set
    off; a bone-white-cored crimson streak and a glowing crimson thread,
    never orange, never brown; deep teal (mobility).
  - Quickened Pulse: a faceted heart-shaped crystal of glowing crimson
    glass, the simple heart symbol shape and not an organ, hurtling toward
    the upper right and tilted forward with speed, jagged flares of light
    bursting off it with each beat, long speed streaks trailing behind it to
    the lower left, a coil of dark red mist snapping apart and falling away
    where it started; a bright crimson crystal with a bone-white core and
    crimson speed streaks, never orange, never brown; deep teal.
  - Vital Offering: an empty dark iron gauntlet, no arm inside, held out
    level with its fingers open and its palm turned down, seen from the
    side, a single smooth unbroken stream of luminous crimson light pouring
    down from its palm toward the lower right and blooming into a soft glow
    where it lands; a stream of luminous crimson light with a pale
    rose-white core, never orange, never brown; deep royal blue (team
    utility).
  - Crimson Font: a low square-cut dark stone font on a short thick
    pedestal, seen at a three-quarter angle from slightly above, angular and
    never round, brimming with luminous crimson light that overflows its lip
    and spills down all four sides in glowing sheets onto the flagstones, a
    soft glow rising off its surface; luminous crimson light with a pale
    rose-white shine on its surface, never orange, never brown; deep royal
    blue.
  - Red Wellspring: a tall fountain of glowing crimson light bursting
    straight up out of a jagged crack in a dark slate stone floor, rising
    nearly to the top edge as one strong jet and falling back at its crown
    in bright scattering droplets, the cracked stone around its base lit
    from below; a bone-white core in the jet fading to bright crimson and
    dark garnet at its edges, never orange, never brown; deep royal blue.
  - Communion of Blood: three tall narrow glass tubes of different heights
    and shapes standing side by side, bound with dark iron bands and joined
    at their bases by one curving glass channel, like communicating vessels,
    all three filled with luminous crimson light to exactly the same level,
    a bright ripple passing through the channel between them; luminous
    crimson light in all three tubes and a bright bone-white ripple in the
    channel, never orange, never brown; deep royal blue.
  - Clotting Ward: a curved, jagged plate of crystallised dark garnet
    hanging upright in the air on a slant, still forming, liquid crimson
    light hardening into sharp facets along its edges, a steel sword point
    driving in from the right and stopped dead against its face in a burst
    of bone-white sparks; crimson light hardening at the plate's edges and
    bone-white sparks, never orange, never brown; deep royal blue.
  - Opened Artery: a thick branching rod of dark garnet crystal, like a vein
    made of crystal, rising from the lower left, cracked open near its top,
    a single strong bright arc of crimson light gushing out of the crack and
    curving across the square to the lower right; a bone-white core in the
    gushing arc fading to bright crimson, never orange, never brown; deep
    royal blue.
  - Thinned Blood: a single large drop of liquid light falling through the
    dark, its upper half rich crimson and its lower half thinned to a pale
    watery pink that is almost clear, the drop stretching and splitting in
    two as it falls, thin pale trickles leaking out of the split; rich
    crimson fading to pale watery pink, never orange, never brown; deep
    royal blue.
  - Shoulder the Wound: an empty dark iron breastplate standing upright, no
    body inside, seen from the front at a slight angle, two writhing black
    oily tendrils being drawn out of its front and pulled away toward the
    upper left by a thin crimson thread wound around them, the iron gleaming
    clean where they have left it; a crimson glow along the thread where it
    grips the black tendrils and a bone-white gleam on the cleaned iron,
    never orange, never brown; deep royal blue.
  - Kinbond: a single glowing crimson thread tied in one tight, intricate
    knot at the centre of the square, its two ends running out to the lower
    left and upper right corners and pulled taut, small bright pulses of
    light travelling along both ends toward the knot, the knot never a loop
    or a circle; a glowing crimson thread with bone-white pulses and a
    bright knot, never orange, never brown; deep royal blue.
  - Exchanged Hearts: two faceted heart-shaped crystals, the simple heart
    symbol shape and not organs, passing each other in mid-air in opposite
    directions along one open S-shaped curve of crimson light, one glowing
    bright crimson and rising toward the upper right, the other dim dark
    garnet and sinking toward the lower left, motion streaks behind each, an
    open S, never a loop or a figure-eight; one bright crimson crystal with
    a bone-white core and one dim garnet crystal, never orange, never brown;
    deep royal blue.
  - Lifeprice (passive): a heavy dark iron balance scale with a tall central
    post, shown whole and not cropped, its beam tipped steeply to the left,
    the low pan on the left holding a single bright drop of crimson light,
    the high pan on the right holding a small heap of pale bone-white
    crystal shards that cannot outweigh it, the scale all dark iron and
    never gold; a bright crimson drop with a bone-white core and pale
    bone-white crystal glints, never gold, never orange, never brown; deep
    royal blue.
  - Bled Thin (passive): a tall narrow shard of crystal standing upright,
    almost all of it emptied to clear cold grey glass, only a thin sliver of
    liquid crimson light left at its very base, but that sliver blazing so
    bright that it lights the whole shard from below; a blazing
    bone-white-hot sliver of crimson at the base lighting the cold grey
    glass, never orange, never brown; deep royal blue.
  - The emblem `bloodbinder-emblem`: a long heavy dark iron needle with a
    large eye, thick enough to read boldly, standing upright on a slight
    slant with its point down, whole and not cropped, threaded with a
    glowing crimson thread that flows out of its eye and winds once around
    its length in a loose open curve, the thread's free end trailing off to
    one side, never a loop or a circle, as a proud class emblem; a glowing
    crimson thread with a bone-white shine, bright saturated colours, never
    orange, never brown; near-black cool blue-black night (the emblem
    ground).
- **Generated** by Claude on 2026-12-17 with Meshy's image-to-image, model
  `nano-banana-2-1` (4 credits an image, 104 credits for the 26), on the
  user's Meshy account at the user's request, through the Meshy MCP server
  (`meshy_image_to_image`), one square (1:1) image per call, each sent with
  the three references above as separate images. Meshy returns 1024 px
  PNG; each was saved as a JPEG master (quality 95). Each prompt was
  built by a script from the template and the prompt list's three fields.
- **Remade:** none; all 26 are first takes. Meshy refused none.
- **Meshy task ids** (image-to-image) of all 26:
  `vital-offering` `01a28285-5084-7043-9eef-22bcfa1ace69`,
  `crimson-font` `01a28285-62dd-72a4-aacb-00c467e0cff6`,
  `red-wellspring` `01a28285-7509-778b-b9fa-b6b0c677fc93`,
  `communion-of-blood` `01a28285-8756-762b-a3d2-4d619e4112a9`,
  `clotting-ward` `01a28285-991f-7247-9778-254761525ef2`,
  `opened-artery` `01a28285-c273-735c-b061-20fa51e016c5`,
  `vein-hook` `01a28282-af07-742b-b37f-f448a7b43c5d`,
  `bursting-vessels` `01a28283-5778-771b-9e88-284b7e34ef43`,
  `curdle` `01a28283-69b1-7450-a1d9-55b3bfa876a1`,
  `heartseize` `01a28283-7c7a-727d-8e30-6f68f1b575a4`,
  `bloodless-swoon` `01a28283-8f38-75a5-a401-6483a1cc9cd4`,
  `vertigo-bloom` `01a28283-a1c6-7347-af7d-90650a793fb7`,
  `leaden-veins` `01a28283-b48c-7748-ae74-066f392cfbd2`,
  `congealing-pool` `01a28283-c7dc-75c9-9bc9-a60033d63771`,
  `ichor-carapace` `01a28283-d970-76c3-9cd8-2febd4eb8cb8`,
  `coagulant-skin` `01a28285-0764-72a1-ab78-6747ceda8c9e`,
  `reclaim-the-spilled` `01a28285-1908-70bc-a585-6a433b5862f9`,
  `threadwalk` `01a28285-2b9b-72a3-a468-cf8e680ff070`,
  `quickened-pulse` `01a28285-3e8f-7057-af93-8d99c02eda0e`,
  `thinned-blood` `01a28285-d408-76a0-b444-27a7b691081a`,
  `shoulder-the-wound` `01a28285-e698-74f6-95fd-134fbbd4ceb0`,
  `kinbond` `01a28285-f8c2-74bc-9f31-7d8d73e52d26`,
  `exchanged-hearts` `01a28286-0be5-777c-a545-9a405bf378c4`,
  `lifeprice` `01a28286-1ea3-72f1-8b9b-fcdde0369765`,
  `bled-thin` `01a28286-30d8-72c0-a268-75ab2215d963`,
  `bloodbinder-emblem` `01a28286-4329-753c-b383-e20321ef5040`.
- Claude looked at each master against the rejection checklist (text or
  runes, a border, frame, ring or circle, a face or figure, brown, wood or
  leather, unreadable at slot size, a subject that does not match) and on a
  128/40 px contact sheet. `nano-banana` models are Google's Gemini image
  models, so the output probably carries Google's invisible SynthID
  watermark (not checked). AI assistance does not establish exclusive
  rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/bloodbinder/`,
  all 1024² JPEG:
  `vital-offering.jpg` `f5b510603701c47924dbe21801c1fdef8d6f691c6022c3765210c4ceef12144f`,
  `crimson-font.jpg` `44cc0d63e200f895e00afe019267fcf407bdf152f3618db1acc538a3f03f0228`,
  `red-wellspring.jpg` `7068158eca706d384585258418dbc8685219433dc468126b3abe0d6712ab51b7`,
  `communion-of-blood.jpg` `33a0cfd39e7e1e0ab07cc86e7d10d540cf6667d7887a9931e240b1303e3994df`,
  `clotting-ward.jpg` `d784b2089a4ac6870252000f06053252ffb02cd24de1cb5dd960898cd38de0c7`,
  `opened-artery.jpg` `a70573d7c0a50be86ac723deb95129372e50cf0f2d3bc362d7d8b095f38a32a6`,
  `vein-hook.jpg` `fb01df719cf211ab6960d3f465ff92e47f18b95d98ccecf03ff1c8de7ca5e2d4`,
  `bursting-vessels.jpg` `70a11b0799a2e2e2fe291433b7a90cc65a56219fdfd5a7f4059b053cd6c2a1e1`,
  `curdle.jpg` `2ab3647a18084f1c7d3db23a10b912a68e27a0bfe3d139365c0d782c846de426`,
  `heartseize.jpg` `b5f91b185d3f2f7d362a4ad212e1647890897e2d31cbb2fa9d37896d1ec73a0a`,
  `bloodless-swoon.jpg` `3aec9ec754579059e9ec88a254752e088adeb56a1995bac795a364cd44b3fb3e`,
  `vertigo-bloom.jpg` `0aee7cd6a21be54d8fdf5c7c8008465b89ad0863c4b248944625dcaddd697fa9`,
  `leaden-veins.jpg` `47956ee107539356dfc64156c1bb9053faa72aa53c2b498d9545fa8dd2d13949`,
  `congealing-pool.jpg` `5aa1a09eb7a854bf6502493fab150896ff74da93040396fb0f780d3bdd0b127a`,
  `ichor-carapace.jpg` `6ee1c90192746ca70d7749c95781b3e212caa6f8c1f60c350e29c95479e7a76b`,
  `coagulant-skin.jpg` `234f101f430066b82590d4a6ed49a86d6061d0f55f6f63ed8c818eee40ca155a`,
  `reclaim-the-spilled.jpg` `4642a40c499b931fc3aad7751802d7be98730f5e7d84f972b2cf48ffce613e88`,
  `threadwalk.jpg` `cc8c81e5a8c9333cdf52f06d7c0a53125259bf87ef02b403bf18c14e8fd1356f`,
  `quickened-pulse.jpg` `611b8dba9b7ad2567c7587e5bbb286fa395823680a545661de223fec162bfe7a`,
  `thinned-blood.jpg` `beb27bf95194d5e202e1204a42e75befd0bc4d371f76b66eb62a02dcf3e6723b`,
  `shoulder-the-wound.jpg` `34fbdd0862dfe8e126cc1fc33a56e4a59b0352df9d93b01792f5bc988455f931`,
  `kinbond.jpg` `917ca0c7a666adfcfdda1327a680596de64ff714da1e68e244b47e06267df651`,
  `exchanged-hearts.jpg` `916f660f86358a0cc1729afa67dcfe0327de96eb6817531c66284dd405889953`,
  `lifeprice.jpg` `f6a896d87381ede505282c7969b8972f76bb2a8c00f067aa39c6118822af63b5`,
  `bled-thin.jpg` `5b11d258d861a37543ae4924b545ab7e4b18c1e61f6265b3495544e96fea1bcd`,
  `bloodbinder-emblem.jpg` `eed706854d80deb2b021b2491b74e764785dae9b3c76b8fb1f22caa6e1c96056`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** every icon paints its own ability's subject,
  none with text, a face or brown. Seen on the 128/40 px sheet:
  **Leaden Veins** (dull grey lead veins on violet) is the lowest in
  contrast and its branching veins could read as roots or a clawed hand;
  **Bloodless Swoon** (a drooping pale rose) is slight at 40 px;
  **Bursting Vessels**' dark glass tubes read as bare twigs;
  **Opened Artery**'s crystal rod branches like fingers; **Curdle**'s
  stream falls through a broken iron collar and **Thinned Blood**'s drop
  hangs from an iron spout, neither asked for; **Threadwalk**'s and
  **Kinbond**'s threads run into iron anchors in the corners (Kinbond's
  lower one a ring cut by the edge), and Kinbond's knot is a round
  ornamental knot, nearly a ball at 40 px; the **emblem**'s thread runs
  through the eye and crosses itself around the needle in a figure-eight
  curve, though its prompt said never a loop; **Congealing Pool**'s boot
  has a raised heel; **Ichor Carapace**'s cocoon reads as an egg. Three
  icons show a blade striking a garnet surface (Ichor Carapace and
  Coagulant Skin on slate, Clotting Ward on blue) and three a heart
  crystal (Heartseize on violet, Quickened Pulse on teal, Exchanged Hearts
  on blue); their grounds and compositions differ. No gold or orange
  anywhere. All accepted as they are, pending the user's review.
## Wildkeeper icons (2026-12-17)

`assets/icons/spells/{seedbloom,heartwood-mend,pack-oath,lichen-mantle,stand-over,briarcut,gnawing-brambles,sharp-bark,bowl-over,drowsing-pollen,bristling-howl,send-the-hound,heaving-roots,sink-to-the-roots,mossguard,sap-draught,trade-ground,loping-stride,gnaw-away,draw-out-the-venom,sheltering-canopy,the-rootbound-hound,through-the-hound,wildkeeper-emblem}-{128,256}.webp`:
all 24 of the Wildkeeper's icons (its 21 abilities, Briarcut, its basic
spell, among them; the passives The Rootbound Hound and Through the Hound;
and the class emblem), so **24 of 24 are painted and none are pending**;
Break Free is shared and already painted. The Wildkeeper has no weapon of
its own (the hound's bite is not an icon), so there is no separate attack
icon. All 24 were made with Meshy's image-to-image, not with `agy` or the
Gemini web app, from one prompt per icon written for the set (the hound in
7 of the 24: whole in Bowl Over, Bristling Howl, Send the Hound, Stand
Over and The Rootbound Hound, its head in Sharp Bark and its jaws in Gnaw
Away; Pack Oath shows only its paw print and the emblem is a hound's fang;
bark always black bark, heartwood a pale ivory-gold light and sap
amber-gold light, never brown or wood-coloured).

- **Every prompt** was the brief's template, word for word as for the
  Necromancer, the PlagueDoctor and the Riftcaller ("Square game ability
  icon, a hand-painted stylized fantasy digital painting with visible
  painterly brushwork, ... No text, no letters, no numbers, no runes, ...
  no border, no frame, no ring, no circle, no circular halo, no badge, no
  UI elements, no watermark, no characters or faces, no brown, no wood, no
  leather. ... Background: ... filling the whole square edge to edge,
  darkest toward the corners, soft mottled brush texture, no shapes or
  objects in it. Match only the painting style, brushwork, lighting and
  full-bleed framing of the reference icons; paint the new subject above,
  not theirs."), sent with the same three style references as the other
  classes' icons (`test/clout.jpg`, `test/blight.jpg`,
  `shared/break-free.jpg`), with (subject; light; ground):
  - Seedbloom: a large almond-shaped black seed husk lying on a slant, never
    brown, split open along its length, a pale green shoot curling up out of
    the split with two small unfurling leaves and a tight bud at its tip,
    beads of glowing dew on the husk, soft motes rising from the bud; pale
    lichen-green light in the shoot and bud and pollen-gold dew beads, never
    tan or brown; deep royal blue (team utility).
  - Heartwood Mend: a thick gnarled branch of black bark, never brown and
    never wood-coloured, crossing the upper part of the square on a
    diagonal, split open along a deep crack in its underside that glows pale
    ivory inside, a thick unbroken ribbon of glowing amber sap pouring out
    of the crack and falling straight down to the bottom of the square,
    splashing into bright droplets; pale ivory-gold heartwood glow in the
    crack and bright glowing amber-gold sap, bright saturated gold, never
    tan or brown; deep royal blue.
  - Pack Oath: a single large hound's paw print pressed deep into a thick
    cushion of deep green moss, seen at a slight angle from above, its four
    toe pads and heel pad clearly shaped, the print glowing from within,
    three small bright sprouts of healing light springing up from the moss
    at uneven places beside it, not in a ring, a few fireflies drifting;
    pale lichen-green glow in the print and pollen-gold sprouts and
    fireflies, never tan or brown; deep royal blue.
  - Lichen Mantle: an upright flat-topped heater shield seen from the front
    at a slight angle, built entirely of thick layered fronds of shaggy pale
    grey-green lichen and deep green moss over a thin black iron rim, a dark
    iron sword blade biting into its face from the upper right and caught
    fast in the soft layers, a few lichen fronds drifting off; a soft pale
    lichen-green glow along the lichen fronds and a faint pollen-gold
    shimmer where the blade is caught, never tan or brown; deep royal blue.
  - Stand Over: a hound standing braced in three-quarter view, whole from
    nose to tail and not cropped, its legs planted wide and its head lowered
    with teeth bared toward the right, its hide of black bark plates, black
    all over including its legs and belly, never brown, never tan and never
    golden, with a deep green moss mane, sheltering a small bright sprout of
    healing light that grows from the stone between its forelegs, pale
    sparks bursting off its shoulder where blows glance off it; a small
    pollen-gold glow only on the sprout and the stone right around it, the
    hound's black hide lit only by a thin cool pale lichen-green rim light,
    pale lichen-green eyes and white sparks, never tan or brown; deep royal
    blue. Remade from this tightened prompt (below).
  - Briarcut (basic spell): a single long thorned briar stem lashing down
    diagonally from the upper left to the lower right in a fast whiplike
    S-curve, shown whole from its torn-off base to its flicking tip and not
    cropped, the stem black bark, never brown, bristling with long hooked
    pale thorns, a few small deep green leaves torn off and flying, a short
    bright streak trailing the cracking tip; pale lichen-green light
    glinting along the thorns and a sharp pollen-gold flash at the cracking
    tip, bright saturated colours, never tan or brown; deep crimson
    (damage).
  - Gnawing Brambles: an empty closed dark iron helm with a narrow visor
    slit, nothing inside it and no face, standing upright and seen at a
    slight angle, three thick black bramble vines, never brown, coiled tight
    around it from its base up over its crown, their long hooked thorns
    biting into the iron and scoring thin bright scratches, tiny flakes of
    iron breaking off where they grip; pale lichen-green glints on the thorn
    tips and small pollen-gold sparks where the thorns bite the iron, never
    tan or brown; deep crimson.
  - Sharp Bark: the head and neck of a long-muzzled hound in side profile
    facing right, its hide of overlapping black bark plates, never brown, a
    ruff of deep green moss down its neck, one glowing pale lichen-green
    eye, its jaws thrown wide open mid-bark, a blast of sound bursting from
    its jaws toward the right edge as three sharp white zigzag cracks of
    light that split apart a drifting wisp of pale blue spell light, no
    rings, no circles, no writing or symbols in the light; white zigzag
    cracks of sound, a pale lichen-green eye glow and pale blue spell light
    breaking into white sparks; deep violet (crowd control).
  - Bowl Over: a long-legged hound in full leap seen from the side, diving
    down from the upper left toward the lower right, its body stretched out
    and whole from nose to tail and not cropped, its hide of black bark
    plates, never brown, with a deep green moss mane, both forepaws slamming
    into the face of an upright dark iron tower shield and knocking it over
    backward, a jagged uneven white impact flash where they strike, not a
    star, a burst of dust and torn moss flying; a jagged white and
    pollen-gold impact flash and a pale lichen-green glint in the hound's
    eye, never tan or brown; deep violet.
  - Drowsing Pollen: a single curved black twig crossing the top of the
    square, three long soft catkins hanging heavy and drooping from it,
    shedding a thick slow cloud of glowing pollen that drifts down in lazy
    curling swirls and settles into a heavy sleepy haze across the lower
    half, the catkins not lamps and not lit from inside, the light is in the
    falling pollen; soft glowing pollen gold with a few pale lichen-green
    motes, bright saturated gold, never tan or brown; deep violet.
  - Bristling Howl: a hound rearing up on its hind legs in side profile,
    whole from its hind paws to its raised head and not cropped, its head
    thrown back howling toward the upper left, the moss and black bark
    spines along its neck and back bristling straight up, never brown, a
    jagged cone of pale light blasting from its open jaws toward the upper
    left corner, loose leaves and dust blown hard away from it to both
    sides, not a star and not a ring; pale lichen-green and white light in
    the howl and a pale lichen-green eye glow; deep violet.
  - Send the Hound: a lean long-legged hound running flat out from left to
    right, low to the ground and seen from the side, whole from nose to tail
    and not cropped, all four legs stretched in a full gallop, ears laid
    back, jaws open and snapping, its hide of black bark plates, never
    brown, with a deep green moss mane, a long streak of pale light trailing
    from its shoulders and a few torn leaves whirling behind it; two small
    sharp pollen-gold glints at its fangs and a pale lichen-green speed
    streak, never tan or brown; deep violet.
  - Heaving Roots: thick black roots, never brown, bursting up out of
    cracked dark flagstones at the centre and lashing outward to the left
    and right like heaving waves, chunks of stone and clods of dark earth
    flung up and away toward both upper corners, the root tips curling to
    grip, an uneven spray, not a ring and not a circle; pale lichen-green
    light glowing in the cracks of the stone and along the root tips, a few
    pollen-gold motes, never tan or brown; deep violet.
  - Sink to the Roots: a low mound of dark soil and deep green moss on dark
    flagstones, a dozen thick black roots, never brown, arching up out of
    the ground on every side and closing tightly over it like a woven cage,
    the last root tips still curling shut at the top, a soft glow seeping up
    between the roots from something hidden safe beneath; pale lichen-green
    light seeping between the roots with a few pale ivory-gold motes, never
    tan or brown; dark slate blue-grey (defensive).
  - Mossguard: an empty dark iron vambrace and gauntlet, no arm inside,
    raised and angled across the square in a blocking guard, overgrown with
    thick layered plates of black bark, never brown, and cushions of deep
    green moss, a heavy blade glancing off it in a bright spray of sparks
    and torn moss; pale lichen-green light along the moss edges and
    white-gold sparks from the glancing blow, never tan or brown; dark slate
    blue-grey.
  - Sap Draught: a curved drinking horn of glossy black horn, never brown,
    tipped up toward the upper left as if being drunk from, whole from its
    pointed tip to its wide mouth and not cropped, brimming with glowing
    amber sap that spills over its rim in a few thick slow drops, soft motes
    of healing light rising from it; glowing amber-gold sap and pale
    lichen-green motes, bright saturated gold, never tan or brown; dark
    slate blue-grey.
  - Trade Ground: two separate streams of whirling leaves crossing the
    square on two long, gently bowed, nearly parallel diagonal paths, one
    stream of pale lichen-green leaves rushing from the lower left corner to
    the upper right corner along the lower path and one stream of deep green
    leaves flecked with gold rushing from the upper right corner to the
    lower left corner along the upper path, each stream headed by a small
    burst of leaves, the two streams brushing past each other at the centre
    in a brief white flash, both paths open and running corner to corner,
    never curling around the centre, never a spiral, a swirl, a loop, a
    circle or a yin-yang; pale lichen-green and pollen-gold light in the
    leaves and a brief white flash, never tan or brown; deep teal
    (mobility). Remade from this tightened prompt (below).
  - Loping Stride: a rush of loose deep green leaves and pale lichen flakes
    streaming fast from the lower left to the upper right in a long rising
    sweep, a few thin black roots, never brown, snapped in two and falling
    away at the lower left where the rush begins, long bright speed streaks
    running through the leaves; pale lichen-green speed streaks and
    pollen-gold glints on the leaves, never tan or brown; deep teal.
  - Gnaw Away: the open jaws of a hound seen close from the lower left,
    black bark lips, never brown, and long pale teeth, biting into and
    tearing apart a curved translucent pane of pale blue spell ward, the
    ward cracking and breaking into sharp glassy splinters that fly outward,
    only the jaws and muzzle shown, no eyes; pale blue ward splinters and
    pale lichen-green glints along the teeth; deep royal blue.
  - Draw Out the Venom: a single broad leaf, deep green with glowing pale
    veins, curled up at its edges like a cupped scoop and tilted at the
    upper left, drawing a thin twisting stream of dark droplets up out of a
    small black puddle at the bottom, the droplets murky dark green and dull
    crimson at the bottom, turning clear and sparkling as they rise into the
    leaf; a pale lichen-green glow in the leaf veins and a bright clear
    sparkle in the rising droplets; deep royal blue.
  - Sheltering Canopy: three broad overlapping leaves, each as big as a
    shield, arching low over a patch of dark flagstones like a sloping roof,
    seen from the side at a slight angle, dark slanting streaks of falling
    debris glancing off their deep green tops, dappled light falling through
    the gaps onto the safe stones below; dappled pollen-gold light under the
    leaves and pale lichen-green edges, never tan or brown; deep royal blue.
  - The Rootbound Hound (passive): a long-legged hound standing alert in
    side profile facing left, whole from nose to tail and not cropped, its
    front half fully formed with black bark plates, never brown, a deep
    green moss mane and glowing pale lichen-green eyes, its hind legs and
    tail still knotting together out of twisting black roots rising from the
    ground as it regrows; pale lichen-green eyes and pale lichen-green light
    running in the seams of the regrowing roots, a few pollen-gold motes,
    never tan or brown; deep royal blue.
  - Through the Hound (passive): a tall dark slate stone pillar standing in
    the centre of the square, a single thread of pale glowing light running
    in from the lower left, bending sharply around the pillar's right edge
    and continuing to the upper right, where it opens into a small blooming
    bud of healing light; a pale lichen-green thread and a pollen-gold bloom
    at its end, never tan or brown; deep royal blue.
  - The emblem `wildkeeper-emblem`: a single long curved hound's fang of
    pale ivory-white bone, never yellowed and never brown, standing upright
    with its point at the top, a living vine of deep green moss and small
    leaves winding up around it, one pollen-gold blossom open near its tip,
    as a proud class emblem; pale lichen-green light along the vine and a
    bright pollen-gold blossom, bright saturated colours, never tan or
    brown; near-black cool blue-black night (the emblem ground).
- **Generated** by Claude on 2026-12-17 with Meshy's image-to-image, model
  `nano-banana-2-1` (4 credits an image, 104 credits for 26 images: the 24
  first takes and 2 remakes), on the user's Meshy account at the user's
  request, through the Meshy MCP server (`meshy_image_to_image`), which
  calls the same API as the PlagueDoctor's batch script. One square (1:1)
  image per call, each sent with the three references above as separate
  images. Meshy returns PNG; each was saved as a JPEG master (quality 95).
- **Remade (2):** after review, two first takes were remade once from
  tightened prompts. **Trade Ground**'s two leaf streams first wound around
  a bright centre into a spiral close to a yin-yang (its prompt and the
  watch list rule out a loop, circle or yin-yang; its first subject was
  "two streams of whirling leaves swinging past each other across the
  square in an open S-curve, ..., an open S, never a loop, a circle or a
  yin-yang"); it now crosses corner to corner in two open streams.
  **Stand Over**'s gold under-light first turned the hound's legs and
  belly tan and golden brown (against the no-brown rule; its first light
  was "a warm pollen-gold glow from the sprout lighting the hound from
  below, pale lichen-green eyes and white sparks, never tan or brown"); its
  hide is now black all over, the gold kept to the sprout. The first takes
  were not kept as masters (SHA-256
  `4c0db8cd04299a1ea25e3d7d7b6e4452a943310742293423d66f95e8eb1c31cb`,
  Trade Ground, task `01a2828b-cf28-723a-9629-725b438de95d`;
  `4bb92363edafff77ac8ac3fd25038666ed2de13e2bbe8460c319d5860bd8f0a1`,
  Stand Over, task `01a2828e-00fb-7738-aee2-fe9cee62c5bf`; outside the
  repository, unused). The other 22 are first takes.
- **Meshy task ids** (image-to-image) of all 24 (Trade Ground's and Stand
  Over's are the remakes'):
  `seedbloom` `01a2828b-f3b2-77e7-8d2f-e312fed08752`,
  `heartwood-mend` `01a2828c-0702-778c-b117-85821f122304`,
  `pack-oath` `01a2828c-1930-7278-a699-a4a234180676`,
  `lichen-mantle` `01a2828d-ed6b-7211-bdca-1e8aa6816a44`,
  `stand-over` `01a2828f-b3e3-719a-8255-aee18350e343`,
  `briarcut` `01a2828a-e2a5-7137-b5e1-65493abd64ab`,
  `gnawing-brambles` `01a2828a-f5a3-7403-8a4a-2d1e154f9175`,
  `sharp-bark` `01a2828b-09c3-7113-86d0-2b86dc010260`,
  `bowl-over` `01a2828b-1dad-7277-9e48-9c81835e8ec4`,
  `drowsing-pollen` `01a2828b-309f-73a8-977b-1d8b8fe070f0`,
  `bristling-howl` `01a2828b-43ce-73cd-994b-6955e7ca7e1a`,
  `send-the-hound` `01a2828b-571e-745d-b30f-73ce5fb735c8`,
  `heaving-roots` `01a2828b-6917-75a8-8f2f-ed5ba146fa10`,
  `sink-to-the-roots` `01a2828b-96b6-7485-a927-5282a957b14d`,
  `mossguard` `01a2828b-a946-724e-8791-36163479fe8b`,
  `sap-draught` `01a2828b-bbd4-77b6-8071-c9f4f5031519`,
  `trade-ground` `01a2828d-da68-71c5-8a75-5dd9844505e1`,
  `loping-stride` `01a2828b-e184-75d9-86ee-c66d492b0d0e`,
  `gnaw-away` `01a2828e-134c-7510-8144-fe3e7e452a72`,
  `draw-out-the-venom` `01a2828e-2649-77fb-8628-73f030a61e9c`,
  `sheltering-canopy` `01a2828e-38a3-7599-a914-bba61757d673`,
  `the-rootbound-hound` `01a2828e-4b98-72fe-877c-dc808116fe97`,
  `through-the-hound` `01a2828e-5d90-742d-9cb4-942fe23c1638`,
  `wildkeeper-emblem` `01a2828e-6f55-7670-ac4c-517b1c6a2999`.
- Claude looked at each master against the rejection checklist and the
  prompt list's watch list (black bark drifting to brown wood; pollen, sap
  and heartwood gold drifting to tan or brown; Drowsing Pollen's catkins
  reading as hanging lamps; Heaving Roots, Pack Oath's sprouts or Trade
  Ground's S-curve closing into a ring, circle or yin-yang; the impact in
  Bowl Over and the howl in Bristling Howl becoming a symmetric star; Sap
  Draught's horn painted as brown horn), and on a 128/40 px contact sheet.
  `nano-banana` models are Google's Gemini image models, so the output
  probably carries Google's invisible SynthID watermark (not checked). AI
  assistance does not establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/wildkeeper/`,
  all 1024² JPEG:
  `seedbloom.jpg` `7747f2beb4d026e205a76c8a89f6fb7fe5812da9aaff05d60d7817b4f90c9ce7`,
  `heartwood-mend.jpg` `6abcde4cf1f17bf7d927835d79f13102c6fd9f67262c6eb5152e87cb62ace202`,
  `pack-oath.jpg` `0859c1189999dd07751272be4831c2a2d01dc436826d5b743e4f00ca2f285706`,
  `lichen-mantle.jpg` `c5594557bfcd42fd300a7e96b81b98340bed7cdc66a79268dd3642eaa664adee`,
  `stand-over.jpg` `f67cf2118f129aeb04b5e3cb933c5c6931df1d61a90c241b17c583531bf7ac96`,
  `briarcut.jpg` `ba08015a277a2189723ab5d2e36c7c0fbe7bf5379290797c200b27f59b99b922`,
  `gnawing-brambles.jpg` `a7c40cccae98d3a46f31cdc55d1aac04f18875fd1b17e049858a25995395a3dc`,
  `sharp-bark.jpg` `bf866199c6dc54fb4f27f048e89d2d7db47b516a8fc0d62bea3d8d36ab2b7baa`,
  `bowl-over.jpg` `c7773dc76c0c42f9dee236e2164779a814198495ae5aac1f69c8c57dd3a3cc99`,
  `drowsing-pollen.jpg` `9ee08bbd9b128f4dfb8ff58fa7c9b20b8456441374ddb2cc1a7eef45202ad438`,
  `bristling-howl.jpg` `9406c78986d586d40f9861db2af9cc24e08986ffaf69a5de8b3cd41cda764e5e`,
  `send-the-hound.jpg` `44d1728cbecb764e2f71a5f7a2774f0354ed0a1e225d3fa0d1adfdcfac441e5d`,
  `heaving-roots.jpg` `97c5fe6dc7730a9ff8447496ff32313a536492b636c6e65037f2d0d1b3b7299a`,
  `sink-to-the-roots.jpg` `1cd004d75b1bca36f19b0341a5b0cfb076c247d68bf77a134ccde624821a651b`,
  `mossguard.jpg` `1783f733fc022f7fd6b37554d636e49e6a70a2cc220cf673832dc8b4e1972194`,
  `sap-draught.jpg` `f53794b2564c2b16bf1501b377a327cc917d34ab781982c8262ab47ced6bcf11`,
  `trade-ground.jpg` `4766121a5b6f051bdaf1f860de18e3c504f4944aa4473c28a7756fc2e3b200bb`,
  `loping-stride.jpg` `dd0951af2488dd8422df826975c360f80ca6bfaa470a1dc019553c94b6b0e082`,
  `gnaw-away.jpg` `66c791fb6878e648b975b6a1541e66ba49d3879cd71cc9d63a9bd994bb84c788`,
  `draw-out-the-venom.jpg` `a156741f530d349e97cdb43555ed6ef1c42bcbba6aebce9ca80731e0fbe5bd2a`,
  `sheltering-canopy.jpg` `64bb65e12fbf0ccbbd4683c627f6e5f11c4ddc957be530caca884e1b574e5ea5`,
  `the-rootbound-hound.jpg` `162306173371e768dee8cd53ab9d9682239c535424dddfda0dc477e54b374fcb`,
  `through-the-hound.jpg` `fed9b5b0a102ca2fd52e9ba45159c0d9f87ea4a5b167473d705177f57bbaaf57`,
  `wildkeeper-emblem.jpg` `c4bcaf0a1759f9ca03b17f91d952fd8a72277a8a599b65949d116bf512b142f9`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** every icon paints its own ability's subject.
  Seen on the 128/40 px sheet: **Stand Over** (a black hound on royal
  blue), **The Rootbound Hound** and **Sink to the Roots** (black roots on
  slate) are the lowest in contrast of the set; **Bristling Howl**'s hound
  stands on all fours rather than rearing on its hind legs; **Mossguard**'s
  vambrace is seen end on, its open cuff a dark round hole that may read as
  a pipe; **Pack Oath**'s moss cushion is a roundish mound (the sprouts are
  not in a ring); **Heaving Roots** bursts up and out more than to the left
  and right; the emblem's fang stands in a short iron-banded bone socket the
  prompt did not ask for; **Sharp Bark** and **Gnaw Away** show the hound's
  head and jaws, an animal, not a face. Black bark stayed black (Stand
  Over after its remake), no gold drifted to tan, the catkins are not
  lamps, Sap Draught's horn is glossy black and Bowl Over's impact is not
  a star. All accepted as they are, pending the user's review.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## PlagueDoctor icons (2026-12-16)

`assets/icons/spells/{bile-needle,toxic-dart,caustic-rupture,plague-bell,fume-flask,mercy-dose,catching-fever,virulent-load,throat-needle,rigor-dart,slumber-phial,choke-spores,numbroot-dart,resin-bloom,mithridate,waxed-coat,theriac,censer-vault,quicksilver-tonic,wasting-ague,lye-wash,purging-salts,quarantine-shroud,plaguedoctor-emblem}-{128,256}.webp`:
all 24 of the PlagueDoctor's icons (its 21 abilities, Bile Needle, its basic
spell, among them; the passives Catching Fever and Virulent Load; and the
class emblem), so **24 of 24 are painted and none are pending**; Break Free
is shared and already painted. The PlagueDoctor has no weapon, so there is
no separate attack icon. All 24 were made with Meshy's image-to-image, not
with `agy` or the Gemini web app, from one prompt per icon written for the
set (needles and darts in 5 of the 24, each in its own composition; glass
vessels only in Fume Flask, Toxic Dart's reservoir and the emblem, none a
vial tipping over like the Blight sample; no beaked mask, which would read
as a face; the class colour ochre written as bright gold or bile yellow,
never ochre, tan or brown).

- **Every prompt** was the brief's template, word for word as for the
  Necromancer ("Square game ability icon, a hand-painted stylized fantasy
  digital painting with visible painterly brushwork, ... No text, no
  letters, no numbers, no runes, ... no border, no frame, no ring, no
  circle, no circular halo, no badge, no UI elements, no watermark, no
  characters or faces, no brown, no wood, no leather. ... Background: ...
  filling the whole square edge to edge, darkest toward the corners, soft
  mottled brush texture, no shapes or objects in it. Match only the
  painting style, brushwork, lighting and full-bleed framing of the
  reference icons; paint the new subject above, not theirs."), sent with
  the same three style references as the other classes' icons
  (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with
  (subject; light; ground):
  - Bile Needle (basic spell): a long slender needle of clear glass standing
    point down and slightly tilted, shown whole from its blunt top end to
    its fine steel tip and not cropped, its hollow glass barrel filled with
    glowing bile, one heavy drop of bile swelling at the steel tip and a
    second drop falling below it; glowing bile yellow-green inside the glass
    and in the drops, never ochre, tan or brown; deep crimson (damage).
  - Toxic Dart: a short heavy steel throwing dart with three small iron fins
    and a little green glass reservoir set into its shaft, flying fast and
    level from the right edge toward the left, shown whole and not cropped,
    a dart and not an arrow, poison sloshing inside the reservoir, a long
    straight trail of vapour streaming behind it; sickly bright green poison
    in the reservoir and a pale green vapour trail; deep crimson.
  - Caustic Rupture: a thick slab of dark iron plate bulging outward and
    rupturing from behind, a violent burst of caustic liquid spraying out
    toward the viewer through the jagged torn hole, the torn iron edges
    melting and dripping, smoke curling off them; bright caustic green and
    yellow-green spray and hissing green smoke; deep crimson.
  - Plague Bell: a heavy dark iron hand bell with a short iron handle,
    swinging hard to the left mid-toll, its iron clapper striking the inside
    of the rim, a thick mist rolling out of its mouth and spilling downward,
    not hanging from anything and not a lamp; a sickly green mist and a
    shiver of pale green light along the bell's rim; deep crimson.
  - Fume Flask: a towering column of thick poison fumes billowing up from
    the bottom of the square to the top edge and rolling outward at the top,
    rising from a small squat flask of dark green glass lying smashed on
    dark flagstones at its base, the column of fumes the main shape and the
    flask small; thick glowing sickly green fumes, brightest at the base;
    deep crimson.
  - Mercy Dose: a long slender dosing spoon of pale grey steel floating
    level across the square, no hand holding it, a single heavy dark drop
    falling from the tip of its small bowl, quiet and still; a dark green
    drop glowing pale green at its heart; deep crimson.
  - Catching Fever (passive): three short squat pillars of dark slate stone
    standing in a row and receding from the lower left toward the upper
    right, a thin bright thread of fever mist leaping in arcs from the
    nearest pillar to the middle one and on to the farthest, a sickly haze
    clinging around the middle of each pillar, nothing burning on their
    tops; a bright sickly green thread and a pale green haze; deep crimson.
  - Virulent Load (passive): two thick ropes of liquid poison rising from
    the bottom of the square and twisting tightly around each other into one
    heavy braided cord, swelling and dripping as they twist, the braid open
    at the top and never closing into a loop; one rope bright sickly green
    and the other dull grey-green, glowing where the two touch; deep
    crimson.
  - Throat Needle: an empty steel gorget, the curved collar of armour that
    guards the throat, seen from the front at a slight angle with no one
    inside it, pierced clean through by a single long thin steel needle, a
    small puff of vapour bursting from the hole; a bright green needle tip
    and a puff of pale green vapour; deep violet (crowd control).
  - Rigor Dart: a short heavy grey steel dart buried point-first at a slant
    in a slab of dark slate, the slab crazed by uneven branching veins of
    pale crystal spreading out from the dart, lopsided, not symmetrical and
    not a star, a few droplets frozen still in mid-air around it; pale
    green-white crystal veins and frosty white glints; deep violet.
  - Slumber Phial: a single unripe poppy seed head, pale grey-green with a
    flat crowned top, on a long curved stem drooping to the left as if
    nodding off to sleep, a slow heavy haze exhaling from its crown and
    sinking downward in soft curls, no flower petals; a soft pale
    lavender-white haze with a faint green glow at the seed head, never
    brown; deep violet.
  - Choke Spores: a pale grey-green toadstool with a broad cap, tilted to
    the right, its gills blasting a thick fan-shaped cloud of spores out to
    the right, the cloud dense near the cap and spreading into choking dust;
    bright bile-yellow spores with a green glow, never ochre, tan or brown;
    deep violet.
  - Numbroot Dart: a dark iron dart drifting slowly from left to right, its
    head a twisted knot of pale grey-green root with fine rootlets trailing
    back from it, a thick stream of numbing mist sagging heavily downward
    behind it like syrup, the whole dart drooping as if slowed; a cold pale
    blue numbing mist and frost glints on the rootlets, a faint green glow
    in the root; deep violet.
  - Resin Bloom: thick glossy resin bursting up out of cracked dark
    flagstones in tall sticky globs and strands across the lower half of the
    square, like a splash caught frozen mid-burst, a few flying chips of
    stone stuck fast in it, not a ring; bright translucent golden-yellow
    resin glowing from within with a green edge, never tan, orange-brown or
    brown; deep violet.
  - Mithridate: a single long curved chalk-white venom fang snapping in two
    in mid-air, its two halves flying apart, its venom splashing away
    harmlessly into nothing, a bright glow at the break; a bright gold and
    green glow at the break and splashing green venom, bright saturated
    gold, never tan or brown; dark slate blue-grey (defensive).
  - Waxed Coat: the high shoulder and upturned collar of a long black waxed
    coat, empty with no one inside, seen at a three-quarter angle, its
    surface glossy as wet slate, heavy drops of poison beading on it and
    sliding off in bright runnels, not leather; a pale gold-green sheen on
    the black coat and bright green drops sliding off it, never tan or
    brown; dark slate blue-grey.
  - Theriac: a heavy dark slate stone mortar seen from the side at a slight
    angle, a stone pestle leaning in it, heaped with glowing paste, soft
    healing motes rising from it; glowing honey-gold paste and soft green
    healing motes, bright saturated gold, never tan or brown; dark slate
    blue-grey.
  - Censer Vault: a squat black iron censer, a lidded pot pierced with small
    holes, swung on a short thick iron chain in a wide fast arc from the
    lower left up to the upper right, a long billowing ribbon of smoke
    pouring from it and trailing back along the arc, no flame and not a
    lantern; pale grey-white smoke with a sickly green glow and bile-yellow
    embers glowing through the censer's holes, never tan or brown; deep teal
    (mobility).
  - Quicksilver Tonic: a single long splash of liquid quicksilver leaping
    forward from the lower left to the upper right like a running drop, its
    mirror surface bright, its tail breaking into small racing beads; bright
    mirror silver with white glints and a faint green sheen; deep teal.
  - Wasting Ague: a long curved shard of healing crystal standing on a
    slant, its upper tip still glowing bright, the rest withering and
    crumbling into ash as a dull rot creeps up it from the bottom, flakes
    drifting down; a bright green glow at the tip dimming into dull
    grey-green rot and ash; deep royal blue (team utility).
  - Lye Wash: a flat upright kite-shaped shield made of translucent bright
    gold light, seen face on, not round, a thick splash of milky white lye
    flying in from the left and striking it, hissing white foam and smoke
    where it lands, the gold eaten through in ragged holes and flaking away
    into falling sparks; milky white lye foam and a pale gold ward flaking
    away, bright saturated gold, never tan or brown; deep royal blue. Remade
    from this tightened prompt (below).
  - Purging Salts: coarse white salt crystals pouring in a sparkling stream
    from a tipped dark iron scoop at the upper left onto a spreading poison
    stain on dark stone, the stain fading and steaming away where the salt
    lands; sparkling white salt and a sickly green stain fading into clean
    white steam; deep royal blue.
  - Quarantine Shroud: a tall hanging veil of translucent vapour filling the
    middle of the square, a steel sword thrust into it from the right, level
    and horizontal, its blade fouled and blackening with corrosion where it
    entered the veil; a translucent pale green vapour veil and green
    corrosion creeping along the blade; deep royal blue.
  - The emblem `plaguedoctor-emblem`: an alchemist's still of dark iron and
    smoky glass, a pear-shaped belly on a small iron tripod with a long
    curved swan neck reaching out and down to the right, a single bead of
    glowing distillate dripping from the tip of its neck, as a proud class
    emblem; glowing bile-yellow and sickly green distillate, bright
    saturated colours, never ochre, tan or brown; near-black cool blue-black
    night (the emblem ground).
- **Generated** by Claude on 2026-12-16 with Meshy's image-to-image, model
  `nano-banana-2-1` (4 credits an image), through the Meshy API on the
  user's Meshy account, at the user's request: all 24 by the same resumable
  batch script as the Necromancer's 20, calling the same API
  (`/openapi/v1/image-to-image`). One square (1:1) image per call, each sent
  with the three references above as separate images. Meshy returns PNG;
  each was saved as a JPEG master (quality 95). The prompts as first
  written closed with a sentence for one attached picture of three icons
  side by side; it was replaced at send time with the template's "Match
  only the painting style ..." sentence quoted above.
- **Remade (1):** after review, one first take was remade once from a
  tightened prompt: **Lye Wash**'s gold ward first came out as a pale
  cream and tan curved pane that read like a slab of cheese, against the
  no-tan rule (its first subject was "a thick splash of milky white lye
  flying in from the left and striking a curved translucent pane of pale
  gold protective ward, hissing white foam and smoke where it lands, the
  gold eaten through in ragged holes and flaking away"); it is now a flat
  kite shield of bright gold light. The first take was not kept as a
  master (SHA-256 `c04fb30a0212775f3b68fc39ff0cf19c5f91c20b95706b98ca34435408d2c725`,
  outside the repository, unused; its task id was not kept). The other 23
  are first takes.
- **Retouched (1):** the emblem's first take, the master kept, had a faint
  signature-like scribble low on the right. Claude painted it out by
  blurring the box x 800–920, y 870–920 of the 1024 px master into the
  surrounding ground; nothing else was changed. The untouched original
  (SHA-256 `d2bb031a6d5f78c041d9a47e685f7f8da9483903dade118c646f1505ce044694`)
  is outside the repository, unused; the hash below is the retouched
  master's.
- **Meshy task ids** (image-to-image) of all 24 (Lye Wash's is the
  remake's):
  `bile-needle` `01a27df5-c4aa-7440-8c2a-11d384f290cc`,
  `toxic-dart` `01a27df5-c4aa-73f9-b8d1-71e6cea22fc2`,
  `caustic-rupture` `01a27df5-c4ac-73db-b91e-76c4fa415218`,
  `plague-bell` `01a27df5-c4c7-73a0-a5eb-7bd3fa268ebe`,
  `fume-flask` `01a27df6-1358-77de-99ca-059503bbd59e`,
  `mercy-dose` `01a27df6-262a-737a-bb8b-7ca29611c587`,
  `catching-fever` `01a27df6-3816-770a-acec-857d22accacf`,
  `virulent-load` `01a27df6-384c-7271-8a83-0134a8f7a343`,
  `throat-needle` `01a27df6-62b6-74e3-b7d1-28e0c88f326b`,
  `rigor-dart` `01a27df6-7401-76d1-8462-61d0fbc534c1`,
  `slumber-phial` `01a27df6-7500-7675-a48f-b2b8a52cb286`,
  `choke-spores` `01a27df6-8807-7552-9ab7-c9088e57bce3`,
  `numbroot-dart` `01a27df6-b18b-7313-b900-446950286c61`,
  `resin-bloom` `01a27df6-b19c-7501-b02e-190741ecacc6`,
  `mithridate` `01a27df6-d628-74c8-8689-a8a74d5a2e28`,
  `waxed-coat` `01a27df7-0092-7035-a216-5058eeef9f6a`,
  `theriac` `01a27df7-0f20-76b6-98e2-4e8818c50db8`,
  `censer-vault` `01a27df7-37a6-7100-b29c-524596d9c5c6`,
  `quicksilver-tonic` `01a27df7-48f2-76e2-84c0-3d10ab49ad85`,
  `wasting-ague` `01a27df7-4f7d-70c4-af9a-ccd426b3f3ae`,
  `lye-wash` `01a27df8-808f-74ae-b115-537ac5a1e946`,
  `purging-salts` `01a27df7-9772-747e-82a0-8dde1d49be64`,
  `quarantine-shroud` `01a27df7-9f21-74c1-a3d1-2d1f7c756fa4`,
  `plaguedoctor-emblem` `01a27df7-ad97-77ba-a66c-bc711cef8505`.
- Claude looked at each master against the rejection checklist and the
  prompt list's watch list (Fume Flask drifting toward the Blight sample;
  gold and yellow drifting to ochre, tan or brown; the poppy head and the
  toadstool going brown; the bell or the censer reading as a hanging lamp;
  Toxic Dart reading as an arrow; Rigor Dart's veins forming a symmetric
  star; the coat turning to leather; grey on grey at 40 px), and on a
  128/40 px contact sheet. `nano-banana` models are Google's Gemini image
  models, so the output probably carries Google's invisible SynthID
  watermark (not checked). AI assistance does not establish exclusive
  rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/plaguedoctor/`,
  all 1024² JPEG:
  `bile-needle.jpg` `f3dd13c9a417684312402cd749973ceb43d80f60b260ad1c0174ee5f1c2144b1`,
  `toxic-dart.jpg` `eb57f1c4e55d49040d41ff887cdabf8777573c9701c6ca2ce25b4d7a937d4d51`,
  `caustic-rupture.jpg` `aa28ec15b03ab176057b3809f5d75d85755a15f19aba71fa750956901bc181c2`,
  `plague-bell.jpg` `a32b3f93b6cd9262d2181b2314e5087e32bba5fbd0cac3645c5e21267422b838`,
  `fume-flask.jpg` `79bdfcf0e65f8b5ae9739ddde7c95b516389fe5f0de1e22e7e1bd80ca0573038`,
  `mercy-dose.jpg` `57b3386bc85a1ca855a7672e32f160a50b0d22e5364758477352fa7dbb15f2c4`,
  `catching-fever.jpg` `61e71efca440a7d2aa327ee556c9f5b6d6715cc1a48ed9dc5db3e19b3c4397da`,
  `virulent-load.jpg` `37584c94cc504486993d16158cec5bc64e871ad07d5cb5753176661f33e22194`,
  `throat-needle.jpg` `2cccbdd52ec825c1e7414c365657524d57e69e9798439d9bb077cf6424b424bd`,
  `rigor-dart.jpg` `dfbf62f80c41e5a7c53a317654b619d37bf9f184e72e48c94b5867c3f6779734`,
  `slumber-phial.jpg` `a381ee7858e468d078fbed4be9d9768e90dfd2941202a3f8841791f527c8a5a0`,
  `choke-spores.jpg` `127aed1a2461372cef9f31778afbe014b573c9fce0c58f8f30ffaae1bc39fdaf`,
  `numbroot-dart.jpg` `a70f5125062176365332a9e9b9202ba7d5b0f9f0c311bf9bb4ab8baa1dae5a94`,
  `resin-bloom.jpg` `96274029b60f156dd6f519ea3bb40bd5751db151a93205305174ca5cda827787`,
  `mithridate.jpg` `b06fe9196d9f5f5d5aae2a1aa3a4ad45450b4eab0f1387f80b6b83887f4df3fe`,
  `waxed-coat.jpg` `a015cf16680886c4e6e57811167617687b33a382a7d0b243e3d467854d36a3e5`,
  `theriac.jpg` `3bc6ccdd6a153c379dd80b3f37b4d4b9988bf0e72a2821c3e5fbbdc89f92cf53`,
  `censer-vault.jpg` `52d6c771cf3f4f7dfc16b90424dea93583c933459b3652e44147de2e4b03f1c0`,
  `quicksilver-tonic.jpg` `4ecebe3e7d39623ae755e98d5c450c12e159ef5ff0949cf0b0839080c23dc33d`,
  `wasting-ague.jpg` `da67a5fef10158d45aa0a26ea1bf706b457bc98bc01316be31106431f904baae`,
  `lye-wash.jpg` `1bd57a817a6e741a5325505c63002dc160038fcea4f54e17480b3aa0e19a7ed9`,
  `purging-salts.jpg` `c64583473ae1e65fcfc2d2fc2765130362480fbb31f061e6be5e0ecf839e5c4e`,
  `quarantine-shroud.jpg` `2bf5cb9dc45b15d4eafa3f3fa931e181b290ad164ef25d79cf1836a6567b777e`,
  `plaguedoctor-emblem.jpg` `7a64162532486a0c62de617d7de28f17361910fcbf3dcbb0f0aca559b2288e9e`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** every icon paints its own ability's subject.
  Seen on the 128/40 px sheet: **Waxed Coat** is a glossy black coat with
  a pale gold sheen on its edges that could read as leather (its prompt
  says not leather), for the user's judgement; **Mercy Dose** is a thin
  spoon, slight at 40 px; **Catching Fever**'s arcs look like lightning
  leaping between three pillars rather than a thread of mist;
  **Toxic Dart**'s finned dart with its spear-shaped head may read as a
  small rocket; **Censer Vault**'s smoke ribbon curls back on itself
  almost into a ring at 40 px; **Throat Needle**'s gorget is a round
  collar seen at an angle; **Virulent Load**'s braid rises out of a round
  iron drain grate the prompt did not ask for, its rim a ring cut by the
  bottom edge; **Quarantine Shroud**'s sword grip is cut by the right edge
  (the prompt's thrust from the right allows it); **Theriac**'s paste is a saturated orange gold
  and **Resin Bloom**'s resin golden with orange at its core, neither tan;
  **Slumber Phial** (a pale grey poppy head on violet) and **Numbroot
  Dart** are the lowest in contrast of the violet set. No bell or censer
  reads as a lamp, Fume Flask's column of fumes is the subject with a
  small flask, and Rigor Dart's veins are lopsided. All accepted as they
  are, pending the user's review.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Tidesinger icons (2026-12-17)

`assets/icons/spells/{lilting-rill,mounting-swell,brimwater,floodtide-canticle,breakwater-veil,drawn-ashore,saltlash,drowned-note,sunken-bell,shoalsleep-air,saltmouth,dragging-eddy,spindrift-ring,rolling-breaker,sink-beneath,nacre-mantle,freshet,wavecrest-glide,flowing-stride,clearwater-rinse,clearing-refrain,hollow-of-the-wave,call-and-response,tidesinger-emblem}-{128,256}.webp`:
all 24 of the Tidesinger's icons (its 22 abilities, Saltlash, its basic
spell, among them; the passive Call and Response; and the class emblem),
so **24 of 24 are painted and none are pending**; Break Free is shared and
already painted. The Tidesinger has no weapon, so there is no separate
attack icon. All 24 were made with Meshy's image-to-image, not with `agy`
or the Gemini web app, from one prompt per icon written for the set (no
musical notes, rests or staves, which read as writing: her song is a
tuning fork, a horn, a bell, a shell and pearl light; waves in 3 of the
24; the emblem a conch; foam white, pearl nacre and pale sea-foam over
deep blue-green water, never sky blue and never bronze).

- **Every prompt** was the brief's template, word for word as for the
  PlagueDoctor ("Square game ability icon, a hand-painted stylized fantasy
  digital painting with visible painterly brushwork, ... No text, no
  letters, no numbers, no runes, ... no border, no frame, no ring, no
  circle, no circular halo, no badge, no UI elements, no watermark, no
  characters or faces, no brown, no wood, no leather. ... Background: ...
  filling the whole square edge to edge, darkest toward the corners, soft
  mottled brush texture, no shapes or objects in it. Match only the
  painting style, brushwork, lighting and full-bleed framing of the
  reference icons; paint the new subject above, not theirs."), sent with
  the same three style references as the other classes' icons
  (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with
  (subject; light; ground):
  - Saltlash (basic spell): a long thin whip of seawater cracking through
    the air from the lower left to the upper right in a tight S-curve, shown
    whole from its start to its cracking tip and not cropped, the water
    glassy dark blue-green with a bright foam-white edge, its tip bursting
    into a spray of jagged white salt crystals and droplets flying outward;
    foam-white spray and glittering white salt crystals with a pale sea-foam
    sheen, never sky blue; deep crimson (damage).
  - Drowned Note: a slender pearl-white tuning fork plunging prongs first
    into dark water on a slant, whole from its stem to its prongs and not
    cropped, its ringing smothered, a burst of silver bubbles streaming up
    off its prongs and a short ribbon of pale light breaking up into the
    murk where the water closes over it, no musical notes or symbols; a
    pearl-white sheen on the fork, silver bubbles and a fading pearl glow,
    never sky blue; deep violet (crowd control).
  - Sunken Bell: a heavy dark iron bell crusted with pale barnacles, never
    bronze and never brown, lying tipped on its side on a dark seabed rock
    with its mouth toward the right, whole and not cropped, a violent jagged
    blast of churned foam and bubbles bursting out of its mouth to the right
    as if it has just been struck, not rings and not circles; a foam-white
    and pale pearl blast with silver bubbles, never sky blue; deep violet.
  - Shoalsleep Air: a single long dark blue-black mussel shell lying half
    open like a tiny boat, rocking on a long gentle swell of dark water,
    tipped to one side mid-sway, its open inside shining bright pearl, a
    slow lazy stream of tiny pearl bubbles drifting up from it, a soft
    drowsy haze of pale lavender light hanging low over the water; a bright
    pearl sheen inside the shell, a pale lavender haze and pearl bubbles;
    deep violet.
  - Saltmouth: a long dark iron horn with a wide flared mouth, lying on a
    slant with its mouth toward the upper right, whole and not cropped,
    never brown, its flared mouth packed shut by a bursting plug of foaming
    salt water and jagged white salt crystals, foam spilling over its rim
    and crusting along its length; foam-white salt crystals glittering and a
    pale sea-foam sheen on the water, never sky blue; deep violet.
  - Dragging Eddy: a long current of dark seawater sweeping in from the
    right edge and curling down and around into a dark sinking hole at the
    lower left, seen from the side at a low angle, streaks of foam stretched
    along it showing the pull, torn strands of dark kelp and a few pebbles
    being dragged along with it, never a flat whirlpool seen from above;
    foam-white streaks and a pale sea-foam glow along the current, never sky
    blue; deep violet.
  - Spindrift Ring: two great curling walls of foam-white spray flung
    outward to the left and right from one point at the centre, like a wave
    splitting apart on an unseen rock, droplets and spindrift flying out to
    both edges, a narrow dark gap at the centre where it began, never a ring
    and never a circle; bright foam-white spray with pale pearl glints,
    never sky blue; deep violet.
  - Rolling Breaker: a long low heavy breaker of churning white foam
    tumbling forward from left to right across the lower two thirds of the
    square, seen from the side, its curling face dark blue-green and its
    crest boiling into foam, three dark stones flung ahead of it to the
    right; a foam-white crest and a pale sea-foam sheen on the dark water,
    never sky blue; deep violet.
  - Sink Beneath: a tall pillar of glossy dark seawater slumping and melting
    straight down into a still dark pool on black stone, its top dissolving
    into falling droplets, its sides running down in glassy sheets, the
    pool's surface flat and calm with no ripple rings; a pale pearl sheen
    along the melting water and foam-white droplets, never sky blue; dark
    slate blue-grey (defensive).
  - Nacre Mantle: a curved upright guard of thick overlapping plates of
    shining mother-of-pearl, layered like great fish scales into one tall
    curved shell, empty and standing on its own, seen at a slight angle, a
    dark iron blade glancing off its face in a spray of bright sparks; an
    iridescent pearl-white and pale pink nacre shine and white sparks, never
    sky blue; dark slate blue-grey.
  - Freshet: a spring of clear fresh water bursting out of a narrow cleft in
    a jagged dark slate rock face at the upper right, gushing out and arcing
    down to the lower left in a bright sparkling cascade, splashing into
    droplets; clear sparkling water with a pale sea-foam glow and foam-white
    splashes, never sky blue; dark slate blue-grey.
  - Wavecrest Glide: a thin sharp-crested wave racing low across a flat dark
    sea from the lower left toward the right, a bright point of foam riding
    its crest at the front, its crest peeling up behind it into a long
    rooster tail of white spray, long speed streaks along the water;
    foam-white spray and a pale pearl glint at the racing crest, never sky
    blue; deep teal (mobility).
  - Flowing Stride: a swift current of clear water streaming low and fast
    from left to right in three long parallel ribbons, bursting through a
    tangle of dark kelp strands that snap apart and fall away behind it,
    bubbles and spray left in its wake; pale sea-foam and foam-white streaks
    in the current, never sky blue; deep teal.
  - Lilting Rill: a small trickling cascade of clear water tumbling down
    three stepped ledges of dark slate stone from the upper left to the
    lower right, each fall a short bright lilting arc, tiny droplets
    springing up off each step, no musical notes or symbols; pearl-white and
    pale sea-foam light in the falling water, never sky blue; deep royal
    blue (team utility).
  - Mounting Swell: a single great swell of deep blue-green sea rising from
    the bottom of the square into one tall smooth crest that does not break,
    lit from within so the water glows, a thin lace of foam along its crest,
    its base churning; a pale sea-foam glow inside the water and a
    foam-white crest, never sky blue; deep royal blue.
  - Brimwater: three tall slender jets of glowing water springing up
    together from a dark sea surface that is brimming and overflowing, the
    middle jet the tallest, each jet crowned with a spray of bright
    droplets, the surface around them heaving with foam; pearl-white jets
    with a pale sea-foam glow and foam-white droplets, never sky blue; deep
    royal blue.
  - Floodtide Canticle: a tall twisting column of glowing seawater rising
    from a dark sea floor straight up to the top edge, spiralling as it
    climbs like a waterspout, bands of foam spinning off it, pale pearl
    light pulsing in waves up its length; a pale pearl glow pulsing up the
    column and foam-white bands, never sky blue; deep royal blue.
  - Breakwater Veil: an upright curving curtain of falling water, thin and
    clear like a waterfall standing on its own, seen at a slight angle, a
    dark iron blade striking its face from the right and being turned aside
    in a burst of white spray; a pale pearl shimmer across the water curtain
    and foam-white spray at the strike, never sky blue; deep royal blue.
  - Drawn Ashore: a long reaching tendril of seawater curling in from the
    lower left and wrapped once around a small dark iron kite shield that is
    adrift and tumbling, drawing it back toward the lower left and out of a
    churning dark area on the right, a soft healing glow on the shield where
    the water holds it; a foam-white edge on the reaching water and a soft
    pearl healing glow on the shield, never sky blue; deep royal blue.
  - Clearwater Rinse: a jagged chunk of clear pale sea glass lying on dark
    stone, smeared with three dark stains of black tar and sickly green
    ooze, a bright stream of clear water pouring onto it from the top edge
    and washing the stains off in murky trickles, the glass gleaming clean
    where the water has passed; bright clear water with pearl-white
    highlights, the stains dark green and black, never sky blue; deep royal
    blue.
  - Clearing Refrain: a slanting curtain of bright silver rain falling from
    a thin dark cloud bank across the top of the square onto two dark slate
    standing stones, washing dark stains off them in murky trickles that run
    away, the washed stone gleaming; bright silver rain with pearl glints,
    never sky blue; deep royal blue.
  - Hollow of the Wave: a long low breaking wave seen from the side, running
    from the left edge toward the right across the lower two thirds of the
    square, its crest curling forward and over into a hollow tube that opens
    toward the right, whole and not cropped, its curling lip pouring foam,
    the calm sheltered space inside the tube glowing with soft light, a few
    dark streaks of debris glancing off the wave's outer back, the wave long
    and low, never a spiral, never a ring and never a circle; a soft pearl
    glow inside the tube and a foam-white lip, never sky blue; deep royal
    blue.
  - Call and Response (passive): a single bright droplet falling into still
    dark water at the lower centre, and the water leaping back up from the
    splash in a tall thin column topped by a second droplet springing
    upward, the falling droplet pearl-white and the rising one pale
    sea-foam, no ripple rings; a pearl-white falling droplet and a pale
    sea-foam rising droplet, never sky blue; deep royal blue.
  - The emblem `tidesinger-emblem`: a large spiral conch shell standing
    upright on its pointed spire, seen from the side at a slight angle,
    whole and not cropped, its outer whorls dark slate grey and its flared
    lip and open mouth showing shining iridescent mother-of-pearl, a curl of
    sea-foam spray rising from its mouth, as a proud class emblem; an
    iridescent pearl-white and pale pink nacre shine and foam-white spray,
    bright saturated colours, never sky blue; near-black cool blue-black
    night (the emblem ground).
- **Generated** by Claude on 2026-12-17 with Meshy's image-to-image, model
  `nano-banana-2-1` (4 credits an image, 100 credits for 25 images: the 24
  first takes and one remake), on the user's Meshy account at the user's
  request, through the Meshy MCP server (`meshy_image_to_image`), one
  square (1:1) image per call, each sent with the three references above
  as separate images. Meshy returns 1024 px PNG; each was saved as a JPEG
  master (quality 95). Each prompt was built by a script from the template
  and the prompt list's three fields.
- **Remade (1):** after review, one first take was remade once from a
  tightened prompt: **Hollow of the Wave** first came out as a wave tube
  seen end-on, a round spiral with a glowing centre that read as a circle
  and a circular halo, against the brief (its first subject was "a
  breaking wave seen from the side as it curls over into a hollow tube,
  whole and not cropped, its curling lip pouring foam, the calm sheltered
  space inside the tube glowing with soft light, a few dark streaks of
  debris glancing off the wave's outer face"); it is now a long low wave
  curling over to the right. The first take was not kept as a master
  (SHA-256 `55cae4b81123d399db32c902bc9bbf41a96e91ad95e76157316b49d8759018d8`,
  outside the repository, unused; Meshy task
  `01a2828d-1e3b-71a6-9c85-e7c952757361`). The other 23 are first takes.
  Meshy refused none.
- **Meshy task ids** (image-to-image) of all 24 (Hollow of the Wave's is
  the remake's):
  `lilting-rill` `01a2828c-7d6b-74f4-b928-3aa6847a23d4`,
  `mounting-swell` `01a2828c-8f01-7762-b583-2a7d6d94a6ab`,
  `brimwater` `01a2828c-a033-70b7-a3e6-f017e0d199a0`,
  `floodtide-canticle` `01a2828c-c4ca-77d3-811f-4f39e14fbb48`,
  `breakwater-veil` `01a2828c-d66e-7175-9862-555462b95d7a`,
  `drawn-ashore` `01a2828c-e899-77c7-ba67-adb84775be32`,
  `saltlash` `01a2828b-7ce7-7298-a34f-0528a09c14d8`,
  `drowned-note` `01a2828b-8fd7-722b-b94d-99eaeb22cd0f`,
  `sunken-bell` `01a2828b-a271-74b3-831a-8b771de8f5af`,
  `shoalsleep-air` `01a2828b-b526-735a-b0b1-bf248ef6d0cb`,
  `saltmouth` `01a2828b-c7b2-747c-a600-8e8d2b5c6a3f`,
  `dragging-eddy` `01a2828b-da41-7158-a68a-8441611e5e70`,
  `spindrift-ring` `01a2828b-ec08-7082-87e6-ab7484a0b7b7`,
  `rolling-breaker` `01a2828b-fd6d-71f6-bb26-2a693964aa78`,
  `sink-beneath` `01a2828c-242b-70ae-b3d4-17b6a226b8d8`,
  `nacre-mantle` `01a2828c-3651-7617-be46-b05998d0ec06`,
  `freshet` `01a2828c-484f-77a1-8c8e-1fd8abd3a734`,
  `wavecrest-glide` `01a2828c-5a11-7396-9865-6f5682a9c063`,
  `flowing-stride` `01a2828c-6baa-73d4-8d17-47e82504c731`,
  `clearwater-rinse` `01a2828c-faf1-7584-bd20-5e3af5380bbc`,
  `clearing-refrain` `01a2828d-0c55-7783-b12a-f5f9c8617f7d`,
  `hollow-of-the-wave` `01a2828f-82b4-70f8-9b78-257fffc2ee01`,
  `call-and-response` `01a2828d-3078-74c1-8c82-081a745f2867`,
  `tidesinger-emblem` `01a2828d-42a4-7631-9995-221b8bd10826`.
- Claude looked at each master against the rejection checklist (text or
  musical notes, a border, frame, ring or circle, a face or figure, brown,
  bronze, wood or leather, sky blue, unreadable at slot size, a subject
  that does not match) and on a 128/40 px contact sheet. `nano-banana`
  models are Google's Gemini image models, so the output probably carries
  Google's invisible SynthID watermark (not checked). AI assistance does
  not establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/tidesinger/`,
  all 1024² JPEG:
  `lilting-rill.jpg` `a9c05bc6cdef623dab9acfd0f0c7ee2b0621d5dfa2e399155ea07384cf50b2b0`,
  `mounting-swell.jpg` `8adc0dc71069bc45f33e4e1bab0a7669d7bdd6f94d52bf86a49d76c8d36c6940`,
  `brimwater.jpg` `46efb13d2df2b031a1c33548166908c34e178d25524132e02f9e132496a23392`,
  `floodtide-canticle.jpg` `48784eec573298f2d78e19e196328d4fc23e4a08229013a052d4075e358d28d5`,
  `breakwater-veil.jpg` `1bb72f0f2d1d3194ceaadd5686b3e18792ee03d7b9ad03e8293d9d88def93629`,
  `drawn-ashore.jpg` `1fb3171b846bf894cd01895767416e80d566720598a59b6a312114c0527da076`,
  `saltlash.jpg` `9cdde3761b3739e5ab8a2a3ddd33247b08f3d467ab49c52cf69308277e36bb77`,
  `drowned-note.jpg` `df4ac6c53b1f7501990f7fdfd52bee1fea87c7bd06f3c813d08f2d2d9c594190`,
  `sunken-bell.jpg` `e02e5770fa054c4f700974688aab505b0c37420b5ca96a332a24cb33365e4530`,
  `shoalsleep-air.jpg` `e800a4c298fe7ed5abbfc0200772a8481ada9e13f19d350fc5217619889d9e32`,
  `saltmouth.jpg` `6610a441f7275e0ff5f2f8bc771e7d7813289216872d75dbcf2a182f90a2cafc`,
  `dragging-eddy.jpg` `501483a5d9f8b484955a201cd3956421fc3f73fe372382122ee097e94f3de2c4`,
  `spindrift-ring.jpg` `ccb62e935ef1104a519a04535fad85f3a6b477b57cdc92476d285db7aa3cb962`,
  `rolling-breaker.jpg` `3659155e3af4e2bf46e9ea32197aa17486e81477bac86878b1524784c9659ee9`,
  `sink-beneath.jpg` `d0f3c8012da1f7b65e97fb881025edef4cb39fb268651d2f822e76709686d315`,
  `nacre-mantle.jpg` `06cea5fe2a4675a38325ed70ed51453c8c5e48a409701a4de8fa1ac25940e608`,
  `freshet.jpg` `f23a351af079f670fc96e77f30275159eb6adcc5512fa62b5931fe94ad44aaf1`,
  `wavecrest-glide.jpg` `fb4c62fb50299b8215102c05024ee842b3d53425c4c069b1df7e77c13a14d63c`,
  `flowing-stride.jpg` `b44ff5bedd67c75d26ad262d35dd96b91e1ccf1f442a6d4b43b1220fb48f751b`,
  `clearwater-rinse.jpg` `e6e2158929754cac430aa079d480fb3709af021faa45c6ac3d9856ef8481210b`,
  `clearing-refrain.jpg` `92388befdcec5bdeb721212f4e577078cebb5d9e36f12f9ee094b739e9178a3f`,
  `hollow-of-the-wave.jpg` `29ee204ad1c01f2084bb8565286e037a3c52b646a2add18dd0a9642e4195eba0`,
  `call-and-response.jpg` `dc4326ca5cb9fe5d9ef24d19f9c378fb43344e2b086dbe1cbb6a64e33a1b6426`,
  `tidesinger-emblem.jpg` `6a87b47bcde9b4747f23c310423c88ad34ee232fe974947926ca96f23c06c27c`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** every icon paints its own ability's subject,
  none with text, musical notes, a face, brown or bronze. Seen on the
  128/40 px sheet: **Sink Beneath** (a dark melting pillar of water on
  slate) is the lowest in contrast and looks like a melting candle;
  **Drowned Note**'s tuning fork is thin and could read as a carving fork;
  **Shoalsleep Air**'s mussel is dark on violet; **Saltlash**'s whip
  springs from an iron handle in the lower left corner, cut by the edge,
  not asked for; **Sunken Bell** keeps the small hanging loop on its
  crown; **Nacre Mantle**'s pale pink scaled guard could read as a
  pinecone; **Hollow of the Wave**'s remake has cream foam and a dark,
  stony back. Waves in **Mounting Swell**, **Rolling Breaker**,
  **Wavecrest Glide** and **Hollow of the Wave**, and falling water in
  **Lilting Rill**, **Breakwater Veil** and **Freshet**; their grounds
  and compositions differ. No ripple rings, no sky blue. All accepted as
  they are, pending the user's review.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Necromancer icons (2026-12-16)

`assets/icons/spells/{pallid-bolt,soulwither,requiem-spike,reapers-crescent,gravetide,unleash-the-starved,carrion-bloom,ledger-of-souls,the-hollow-host,hush-of-the-grave,clutching-dead,dread-visitation,choir-of-the-unburied,weight-of-years,gravemire,sealed-phylactery,ossuary-mantle,stitch-the-vessel,ashen-flight,funeral-march,hollow-brand,rend-the-ward,grave-wardens,necromancer-emblem}-{128,256}.webp`:
all 24 of the Necromancer's icons (its 21 abilities, Pallid Bolt, its basic
spell, among them; the passives Ledger of Souls and The Hollow Host; and the
class emblem), so **24 of 24 are painted and none are pending**; Break Free
is shared and already painted. The Necromancer has no weapon, so there is
no separate attack icon. All 24 were made with Meshy's image-to-image, not
with `agy` or the Gemini web app, from one prompt per icon written for the
set (bone is the subject in 12 of the 24; no skulls, no faces and no Ghoul
bodies anywhere; the emblem is a bone quill, not the scythe).

- **Every prompt** was the brief's template, word for word as for the
  Sunwarden ("Square game ability icon, a hand-painted stylized fantasy
  digital painting with visible painterly brushwork, ... No text, no
  letters, no numbers, no runes, ... no border, no frame, no ring, no
  circle, no circular halo, no badge, no UI elements, no watermark, no
  characters or faces, no brown, no wood, no leather. ... Background: ...
  filling the whole square edge to edge, darkest toward the corners, soft
  mottled brush texture, no shapes or objects in it. Match only the
  painting style, brushwork, lighting and full-bleed framing of the
  reference icons; paint the new subject above, not theirs."), sent with
  the same three style references as the other classes' icons
  (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with
  (subject; light; ground):
  - Pallid Bolt (basic spell): one long thin splinter of chalk-white bone
    flying diagonally from the lower left to the upper right, shown whole,
    slightly curved like a sliver, not an arrow (no arrowhead, no
    fletching), a long trail of grey-violet smoke and tiny flakes of bone
    breaking off; a cold violet glow along the splinter, the bone never
    yellowed, tan or brown; deep crimson (damage).
  - Soulwither: an upright cracked ribcage of greying chalk-white bone seen
    from the front, ribs and breastbone only, no skull, no spine above it
    and no body, a translucent wisp of soul-light drawn up out of its hollow
    and unravelling thread by thread toward the top edge; violet soul-light
    fraying into pale lilac threads; deep crimson.
  - Requiem Spike: a long four-sided spike of blackened iron driving
    steeply down from the upper right, shown whole, about six times as long
    as it is wide, its edges glinting bone-white, its point plunging into a
    bank of pale grey mist that tears open round it; a cold violet glow down
    its edges, flaring at the point; deep crimson.
  - Reaper's Crescent: the long curved blade of a spectral scythe of
    translucent chalk-white bone, with a short stub of black iron haft,
    sweeping level through the lower half from right to left, leaving one
    wide open arc of light that never closes into a circle, soul-motes
    rising from it; a bright cold grave-teal wake; deep crimson.
  - Gravetide: a tall curling wave of grey grave ash and broken chalk-white
    bones (ribs, long bones, finger bones, no skulls) rearing up from the
    lower left and cresting to the right like a sea wave about to break;
    bright grave-teal soul-light foaming along the crest; deep crimson.
  - Unleash the Starved: three long hooked claws of chalk-white bone, the
    bare finger bones of three gaunt hands with no arms or bodies, lunging
    together from the lower left to the upper right, each trailing a streak
    of soul-light, the streaks meeting in a small ragged burst; grave-teal
    streaks and a violet-white burst; deep crimson.
  - Carrion Bloom: a swollen bud of overlapping grey bone plates bursting
    open from inside like a flower, lopsided, not symmetrical and not a
    star, a gout of soul-light, violet petals and bone shards blasting out
    of its heart toward the upper right; a grave-teal burst and deep violet
    petals; deep crimson.
  - Ledger of Souls (passive): a black iron balance scale from the side on
    a short iron post, its beam tipped steeply, two shallow pans on rigid
    iron rods with no chains and nothing hanging, the lower pan heaped with
    five small teardrop soul-gems, the higher empty, no flames or candles;
    five glowing violet soul-gems with pale lilac-white hearts; deep
    crimson.
  - The Hollow Host (passive): a heavy plain slab of dark grave stone
    shoved half off an open stone tomb, seen at a three-quarter angle from
    slightly above, cracked and uncarved, a thick column of soul-light and
    grey ash spilling up out of the gap; cold grave-teal soul-light; deep
    crimson.
  - Hush of the Grave: long strips of grey burial linen whipping in from
    left and right and binding tight round a flaring burst of pale spell
    light, choking it, the light squeezed out in thin streaks between the
    wrappings, no writing or symbols; pale blue light choked into bright
    lilac-white streaks and sparks; deep violet (crowd control).
  - Clutching Dead: two gaunt skeletal hands of chalk-white bone bursting
    up through cracked black flagstones in the lower half, fingers hooked
    and clenching on empty air, chips of stone flying; cold grave-teal
    soul-light in the cracks and along the bones; deep violet.
  - Dread Visitation: one flat sheet of tattered grey burial cloth flying
    straight at the viewer, spread wide like a torn sail, an empty rag with
    nothing under it (no figure, body, head shape, hood, arms, sleeves, face
    or eyes), its lower edge torn into long finger-like tatters reaching
    past the edges; a cold pale lilac glow in its folds and thin violet mist
    from the tatters; deep violet. Remade from this tightened prompt
    (below).
  - Choir of the Unburied: five long hollow bones of different heights
    standing upright side by side like organ pipes, chalk-white and
    cracked, a howling blast of pale mist bursting from their open tops and
    streaming away left and right in jagged gusts, not a ring; pale
    lilac-white mist with a cold violet glow; deep violet.
  - Weight of Years: a heavy squat block of blackened iron, a plain scale
    weight with a short bar on top, crashing down onto a dark flagstone
    that cracks under it, ash-grey dust and fine grey sand streaming off its
    sides as though it had lain untouched for centuries; a cold violet glow
    in the cracks, the sand never tan, yellow or brown; deep violet.
  - Gravemire: a wide pool of black bog mud at a low angle across the lower
    half, thick ropes of glistening mud stretching up like grasping tendrils
    and dragging back down, chalk-white bones half sunk in it, light glowing
    up from beneath; a bright lilac-violet glow, the mud black, never
    brown; deep violet.
  - Sealed Phylactery: a long six-sided crystal like a narrow coffin-shaped
    gem standing on its lower point, bound by three bands of black iron, a
    bright soul-light sealed inside, a few fine cracks, not hanging, no
    chain, no flame and not a lantern; grave-teal soul-light with a deep
    violet edge; dark slate blue-grey (defensive).
  - Ossuary Mantle: an empty high-collared mantle of overlapping chalk-white
    bone plates (shoulder blades and flat rib slabs layered like armour
    scales) standing upright on its own with no one inside, at a
    three-quarter angle, no skulls; cold grave-teal light in the seams;
    dark slate.
  - Stitch the Vessel: a long curved needle of chalk-white bone mid-stitch,
    drawing a glowing thread through the edges of a ragged gash in a sheet
    of dark grey cloth, the stitched end pulled shut and the far end still
    gaping, the thread trailing in a loose curve; a bright grave-teal thread
    and a soft teal glow where the gash has closed; dark slate.
  - Ashen Flight: a long streak of pale grey grave ash and cinders sweeping
    fast and low from the lower left to the upper right like a gust, dense
    and bright at its head and thinning to drifting flakes at its tail, no
    figure in it; pale bone-white ash with bright cyan-white soul-light on
    its edges; deep teal (mobility).
  - Funeral March: a tall plain grey funeral banner on a black iron pole
    leaning forward to the right, the long ragged cloth streaming straight
    back in a strong wind, ash flakes and motion streaks blowing past, no
    emblem, marks or writing; a bright pale cyan-white glow on its torn
    edges; deep teal.
  - Hollow Brand: a black iron branding rod on a diagonal, shown whole, its
    head a hollow open square of white-hot metal (not a circle) pressed into
    a pool of soft green healing light that hisses away into grey smoke,
    leaving a dark hollow mark; a violet-white hot brand and green light
    turning to grey smoke; deep royal blue (team utility).
  - Rend the Ward: a flat upright kite-shaped shield of translucent pale
    gold glass-like light seen face on (not an egg, not a shell, not
    round), ripped in two from top to bottom by a jagged tear, its halves
    peeling apart, the gold draining from the torn edges and the falling
    fragments turning ash-grey, one small violet soul-light flying out of
    the tear; bright saturated gold, never tan or brown, fading to ash grey;
    deep royal blue. Remade from this tightened prompt (below).
  - Grave Wardens: two tall narrow coffin-shaped shields of fused
    chalk-white bone standing upright side by side and overlapping like a
    wall, a hard blow from the right glancing off their face in white
    sparks; a cold grave-teal shield-light along their seam and edges; deep
    royal blue.
  - The emblem `necromancer-emblem`: a long quill pen with a shaft of
    chalk-white bone and a ragged pale grey-white feather on a steep
    diagonal, point down, its black iron nib dripping one bead of glowing
    soul-ink, no page and no writing, as a proud class emblem; a glowing
    violet soul-ink drop and a pale violet glow along the bone; near-black
    cool blue-black night (the emblem ground).
- **Generated** by Claude on 2026-12-16 with Meshy's image-to-image, model
  `nano-banana-2-1` (4 credits an image), through the Meshy API on the
  user's Meshy account, at the user's request: Pallid Bolt, Hush of the
  Grave, Ashen Flight and the emblem first, as tests, through the
  image-to-image tool of the local `@meshy-ai/meshy-mcp-server` 0.7.0; the
  other 20 by a resumable batch
  script calling the same API (`/openapi/v1/image-to-image`) with the same
  account. One square (1:1) image per call, each sent with the three
  references above as separate images. Meshy returns PNG; each was saved
  as a JPEG master. The prompts as first written closed with a sentence
  for one attached picture of three icons side by side; it was replaced at
  send time with the template's "Match only the painting style ..."
  sentence quoted above.
- **The four tests took several rounds** while the way of sending the
  references was settled: a first round through Meshy's hosted MCP server
  with the three references joined into one picture (`01a27de2-593f…`,
  `-6a72…`, `-7b3a…`, `-8c3a…`) and one more Pallid Bolt with a single
  reference by link (`01a27de9-f5d0…`) came back as cut-outs on transparent
  grounds (the hosted server ran them as text-to-image) and were dropped;
  the kept masters are the last round, through the local server with the
  three references sent separately: Pallid Bolt
  `01a27def-d473-7388-8a1f-65447fd2ec15`, Hush of the Grave
  `01a27def-e62b-72b1-ab95-5bec403aa93f`, Ashen Flight
  `01a27def-f7b9-718e-86c0-0f7d5b23edff`, the emblem
  `01a27df0-0950-7663-93de-c0f477abcd62`.
- **Remade (2):** after review, two first takes were remade once each
  from a tightened prompt: **Dread Visitation** first came out as a hooded
  figure (its first subject was "a tall tattered grey burial shroud
  billowing toward the viewer out of the dark, with no one inside it, no
  head, no hood, no face and no eyes, its ragged hem and torn edges
  stretching forward into long finger-like tatters"); it is now an empty
  flying sheet. **Rend the Ward** first read as a cracked egg (its first
  subject was "a curved translucent pane of pale gold protective ward,
  like a piece of glass shell, ripped in two from top to bottom"); it is
  now a torn kite shield of gold light. The first takes were not kept as
  masters (SHA-256 `6dd4a5c0f6584eb15afede6bcb957e98f38722d317a07c8749b88d467ef3bd56`
  and `8bcf6009f9c1ca716e21a33967e9dd9132f2912f9f9bf1a971e83723f3513a68`,
  outside the repository, unused). The other 18 are first takes.
- **Meshy task ids** (image-to-image) of the 20 made by the batch script
  (Dread Visitation's and Rend the Ward's are the remakes'; the four tests'
  are above):
  `soulwither` `01a27df2-ffc1-7313-bd44-3bafa8e59a26`,
  `requiem-spike` `01a27df2-ffc6-7416-a4de-04c322aa3985`,
  `reapers-crescent` `01a27df2-ffc0-70f9-a8a1-8cf53d0ce1fc`,
  `gravetide` `01a27df2-ffc0-705d-bd4a-719acfe9d933`,
  `unleash-the-starved` `01a27df3-3de1-7738-847c-08eded1c527a`,
  `carrion-bloom` `01a27df3-3e99-7520-9c03-366696d78a6e`,
  `ledger-of-souls` `01a27df3-60b9-7682-b402-9388053613fc`,
  `the-hollow-host` `01a27df3-622e-711a-8ef0-f9d5726be9c8`,
  `clutching-dead` `01a27df3-a000-7153-a763-46590c3fcea7`,
  `dread-visitation` `01a27df5-6293-7754-8e0d-445992e5af92`,
  `choir-of-the-unburied` `01a27df3-d433-75fe-aa09-79466c0e5c1a`,
  `weight-of-years` `01a27df3-f20f-70b2-bcee-baf84df88e34`,
  `gravemire` `01a27df3-fccb-73db-b6d1-a8c22626bd50`,
  `sealed-phylactery` `01a27df4-29ea-7585-9f96-f81f6a1d05bb`,
  `ossuary-mantle` `01a27df4-3620-7524-83ba-52bc95ed4701`,
  `stitch-the-vessel` `01a27df4-3a23-73a1-8733-d1be1e92d84c`,
  `funeral-march` `01a27df4-421f-7127-9008-b9f126aa50d0`,
  `hollow-brand` `01a27df4-91f9-73d5-b919-119dec306b8e`,
  `rend-the-ward` `01a27df5-6289-7442-b74e-0bf025885293`,
  `grave-wardens` `01a27df4-a08b-7410-a046-26d1c15b6cd0`.
- Claude looked at each master against the rejection checklist and the
  prompt list's watch list (bone drifting to yellow or tan, skulls or faces,
  a closed ring, a symmetric star, hanging pans, a lantern, grey on grey at
  40 px), and on a 128/40 px contact sheet. `nano-banana` models are
  Google's Gemini image models, so the output probably carries Google's
  invisible SynthID watermark (not checked). AI assistance does not
  establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/necromancer/`,
  all 1024² JPEG:
  `pallid-bolt.jpg` `5be7a8aa65835d2f4dce66bbeff8ad72e32535aeb8dbbebd9f0cf8d73f2705fc`,
  `soulwither.jpg` `2f9c63bd81da08e4a0e8aa8d797304a18641510cb03afba530043ef099bcebc6`,
  `requiem-spike.jpg` `0de589df2915608bf6f70c53ad844b9a6075dbbf452e1d154c7b00e2f5a67fc1`,
  `reapers-crescent.jpg` `447a07584d0f4f0ea1f500d46bd8170e81f4b1180ae9a328a6fec7554d8c7618`,
  `gravetide.jpg` `bd8470a8bb79532741e7cecc97803074e0fccc64126f889a6d63c610c2a79e1c`,
  `unleash-the-starved.jpg` `12adc453d871b8550cccc43e3734e6120cd357d3c1dedaf3751cdc2e34b43025`,
  `carrion-bloom.jpg` `56b0b485d4e7127ea18870b25aee5cb930d3a55c0723119f6dc0d684b2815f21`,
  `ledger-of-souls.jpg` `77b7f89981fc874c3f467d9dbccef23ee053bc6418ed07187175976da8038678`,
  `the-hollow-host.jpg` `d3b6b29638dc04b02b4a8f80921f881b132e26bc1abb4e3cc1de84270f955549`,
  `hush-of-the-grave.jpg` `bc04be39b908f8a3963a41091ff84103cf94e7b0e0866a8dbebd333d921eef4e`,
  `clutching-dead.jpg` `4035ef9ceeb61961c01fa3e6a29b5c0f82e97848f4b6d8781ffa0b4d30931965`,
  `dread-visitation.jpg` `fdbf6d96022e026b2d5e24fd327e121bf70771a5eb9fa5214db2bdf3a94334ba`,
  `choir-of-the-unburied.jpg` `60ffe5d98357c7cd820c9a9ea72049b1ecdd2f0cbad59eb8cf8f2bc3e7c596a4`,
  `weight-of-years.jpg` `5026d6d52bcab388b8edd7c5dbaccd93b52022eccc96ab82b929153ec442b280`,
  `gravemire.jpg` `8316658255dfbe0114f047665563ab8eb6277d26c56e218bcaf2ad7a4bf17eda`,
  `sealed-phylactery.jpg` `584e870098034c1378f0c37f18a776919771c8d9fb0a2eb8144960e5ec108f09`,
  `ossuary-mantle.jpg` `853d0cf4b46aab974fc0e0cf6379f8bd08aa4717a51134b5e694b61dbafc387c`,
  `stitch-the-vessel.jpg` `03752d8f5c3d0550057601983bb7b15cda19cc11e0aba2116a3f9275cc2004a1`,
  `ashen-flight.jpg` `ee9f1c97f5337d60cf754eec8c6ee60fad43aa9d22e52d21f1979ca0b5012825`,
  `funeral-march.jpg` `ffb0ee3bee2c719b2d744270147152427fbfbd65c8993f3e5b77ecc94c526c59`,
  `hollow-brand.jpg` `40f3457b542ddeacda6d57b04870d57b72b67d7f815d5823934c3140244e1bf9`,
  `rend-the-ward.jpg` `965410c5cff3174580fcf6833c53269df7816738bc86a0de372f786e9dba37c7`,
  `grave-wardens.jpg` `129b6e068907fc3a4873d568c171ac12a6fe8a9d650dcca192af87b1e83ef6d2`,
  `necromancer-emblem.jpg` `a38027535dbfda24de0e92019317ae0c6b9a141d1a9e28cded8aea56d291120f`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** every icon paints its own ability's subject.
  Seen on the 128/40 px sheet: **Ledger of Souls**' pans hang from the beam
  on thin rods like a common balance rather than standing rigid; **Rend
  the Ward**'s shield is a pale cream gold with a grey rim, to check
  against the no-tan rule; **Choir of the Unburied**'s bones stand in an
  iron band on a stone base and its mist streams mostly one way;
  **Stitch the Vessel** is the busiest at 40 px; **Dread Visitation**,
  **Hush of the Grave** and **Gravemire** set grey or black on the violet
  ground and are the lowest in contrast of the violet set; **Ashen
  Flight** may read as a comet; the emblem's thin quill is slight at
  40 px. All accepted as they are, pending the user's review.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Sunwarden icons (2026-12-14 and 2026-12-15)

`assets/icons/spells/{forge-hammer,anvil-blow,chainsweep,searbrand,molten-vigil,crucible-blow,sundown,white-heat,chainbite,anvilfall,kiln-flash,shackle-wrap,hobbling-chain,chain-haul,slagskin,tempered-hide,ember-mend,chainvault,kindled-stride,slagburn,scour,burn-clean,rescue-chain,hearthring,sun-tithe,sunwarden-emblem}-{128,256}.webp`:
all 26 of the Sunwarden's icons (its 22 abilities, the weapon attack's forge
hammer, the passives White Heat and Sun Tithe and the class emblem), so
**26 of 26 are painted and none are pending**; Break Free is shared and
already painted. Thirteen were made with `agy`, thirteen by the user in the
Gemini web app, all from one prompt per icon written for the set (seven of
the 26 show the hammer or the chain; the emblem is an anvil; no sun discs).

- **Every prompt** asked for a square (1:1) image with the same three style
  references as the Gladiator's and the Nightblade's (`test/clout.jpg`,
  `test/blight.jpg`, `shared/break-free.jpg`), and was the brief's template
  as for the Gladiator and the Nightblade ("Square game ability
  icon, a hand-painted stylized fantasy digital painting with visible
  painterly brushwork, ... No text, no letters, no numbers, no runes, ... no
  border, no frame, no ring, no circle, no circular halo, no badge, no UI
  elements, no watermark, no characters or faces, no brown, no wood, no
  leather. ... Background: ... filling the whole square edge to edge,
  darkest toward the corners, soft mottled brush texture, no shapes or
  objects in it. Match only the painting style, brushwork, lighting and
  full-bleed framing of the reference icons; paint the new subject above,
  not theirs."), with (subject; light; ground):
  - Forge hammer (weapon attack): a one-handed forge hammer swinging
    diagonally, shown whole, a square-faced dark iron head with a short
    tapered peen, a long all-iron haft bound with iron bands, a pale motion
    arc behind the head; a dull orange forge glow on the striking face and
    white-gold sparks, never tan or brown; deep crimson (damage).
  - Anvil Blow: a fountain of sparks bursting up and out in a wide fan from
    one point at the bottom centre as a heavy blow strikes hot iron, no
    hammer or anvil, flying flakes of glowing scale; orange and white-gold
    sparks; deep crimson.
  - Chainsweep: a blackened iron chain whipping low and nearly level across
    the lower half in a long shallow wave, links blurred, a flat streak of
    sparks skimming the stone floor; dull gold and orange sparks; deep
    crimson.
  - Searbrand: a thick dark iron plate seen at a steep angle with a brand
    seared into it, an uneven splashing flare of molten sunfire with jagged
    rays of different lengths (not a star, cross or disc), the metal
    bubbling, white smoke rising; molten white-gold fading to orange; deep
    crimson.
  - Molten Vigil: an empty iron gauntlet and vambrace raised and clenched,
    no arm, sheathed in molten white-gold metal dripping from the knuckles
    and wrist; molten white-gold and yellow-white heat; deep crimson.
  - Crucible Blow: a squat dark stone crucible split in two from the rim
    down by an unseen blow, molten white-gold metal bursting out of the
    split; molten white-gold and orange; deep crimson.
  - Sundown: a jagged black ridge across the lower third, a last flare of
    sunfire bursting up from behind it in long straight shafts, no sun
    disc; white-gold shafts fading to deep orange; deep crimson.
  - White Heat (passive): a thick iron bar lying on a slight diagonal,
    white-hot at both ends and fading through yellow and orange to dark
    iron in the middle, heat shimmer, bright flakes of scale; white-hot to
    orange glow; deep crimson.
  - Chainbite: two serrated iron jaws snapping shut from left and right on
    a swirling knot of pale blue spell light, crushing it into fragments
    and sparks, no writing or symbols; pale blue light breaking into white
    sparks; deep violet (crowd control).
  - Anvilfall: a forge hammer driving straight down head first, its long
    haft running up toward the top edge, the iron head crashing into dark
    stone, a flat jagged burst of light and a sideways spray of dust and
    chips; a jagged white and amber flash; deep violet.
  - Kiln Flash: a squat dark stone kiln with an arched mouth, a blinding
    blast of white furnace light exploding out of it in long straight rays;
    white shading to pale yellow; deep violet.
  - Shackle Wrap: a steel sword tumbling away on a steep diagonal, point
    down to the lower left and never upright, a blackened chain coiled three
    times round its grip yanking it away; faint orange heat on the links and
    a cold glint on the blade; deep violet.
  - Hobbling Chain: an empty iron greave with a heavy spiked iron cuff
    clamped round its ankle, dragged backward and scraping a trail of sparks
    along the stone; dull orange sparks; deep violet.
  - Chain Haul: a large iron pauldron on the left, a hooked barb bitten
    into its edge, the barb's chain pulled taut toward the right edge, the
    pauldron yanked off balance with motion streaks; ember-orange heat in
    the barb and chain; deep violet.
  - Slagskin: an upright craggy slab of cooling black-grey slag armour
    cracked into plates by glowing seams, thin smoke curling up;
    red-orange heat in the cracks; dark slate blue-grey (defensive).
  - Tempered Hide: a tall kite-shaped plate of hammered blue steel, point
    down, freshly quenched, white steam billowing off it, a thin shimmer of
    pale gold across its face; pale gold shimmer and white steam; dark
    slate.
  - Ember Mend: an empty iron gauntlet held palm up, no arm, cradling one
    glowing ember, motes of healing light rising; a warm orange ember and
    soft gold-green motes; dark slate.
  - Chainvault: a three-pronged iron grappling hook bitten into a dark
    stone ledge at the upper right, its chain stretched taut to the lower
    left corner, speed streaks rushing up the chain; white-gold streaks;
    deep teal (mobility).
  - Kindled Stride: three burning footprints pressed into dark stone in a
    rising diagonal, each larger and brighter than the last, flames and a
    rush of sparks; white-gold and orange flames; deep teal.
  - Slagburn: a small bright green leaf-shaped sprout of healing light half
    smothered under creeping clots of black slag with dull red cracks, its
    glow choked; green glow dimming under dull red heat; deep royal blue
    (team utility).
  - Scour: a curved translucent shard of pale blue protective ward, like a
    piece of glass shell, torn off and shattered by a lashing whip of white
    flame; white-gold flame and pale blue fragments; deep royal blue.
  - Burn Clean: a jagged iron barb dripping sickly green venom, wrapped in a
    clean white-gold flame that boils the venom away as green smoke; a clean
    white-gold flame and fading green smoke; deep royal blue.
  - Rescue Chain: an empty iron gauntlet lifted up and back toward the
    upper left by a blackened chain wrapped twice round its wrist, a warm
    protective glow along the links; bright saturated gold, never tan or
    brown; deep royal blue.
  - Hearthring: a wide low iron fire basket on short iron legs on dark
    flagstones, heaped with glowing embers, its light spreading across the
    stones and holding back the dark; warm white-gold and orange; deep royal
    blue.
  - Sun Tithe (passive): a single heavy drop of molten white-gold sunfire in
    the upper centre, three thin gold threads running down and out from it,
    each ending in a small curved shard of translucent gold light like a
    scale of armour; molten white-gold and fine gold threads; deep royal
    blue. Regenerated from a tightened prompt (below).
  - The emblem `sunwarden-emblem`: a black iron anvil seen from the side at
    a slight angle, a fierce plume of sunfire flaring straight up from its
    face in long tongues of flame, no sun disc, as a proud class emblem;
    white-gold sunfire with bright gold edges; near-black cool blue-black
    night (the emblem ground).
- **Generated with `agy` (13):** Forge hammer, Anvil Blow, Chainsweep,
  Searbrand, Molten Vigil, Crucible Blow, Sundown, White Heat, Chainbite,
  Anvilfall, Kiln Flash, Shackle Wrap and Hobbling Chain, by Claude (the
  step d implementer) on 2026-12-14 with `scripts/gen-image.sh`: Google
  Gemini image generation (Nano Banana) through the Antigravity CLI (`agy`,
  its image-generator subagent, default orchestrating model) on the user's
  Gemini subscription, authorised for this plan; one image per call. A
  resumable batch script made the first seven and Hobbling Chain between
  00:26 and 00:37 local, then hit the image quota (HTTP 429
  `RESOURCE_EXHAUSTED`); its rerun made White Heat at 05:36 and Chainbite,
  Anvilfall, Kiln Flash and Shackle Wrap between 05:37 and 05:40, then hit
  the quota again (its messages gave resets from about 4 h 40 min to
  117 h away).
- **Generated by the user in the Gemini web app (13):** Chain Haul,
  Slagskin, Tempered Hide, Ember Mend, Chainvault, Kindled Stride, Slagburn,
  Scour, Burn Clean, Rescue Chain, Hearthring, Sun Tithe and the emblem,
  made by hand in the Gemini web app (Google Gemini image generation on the
  user's consumer Gemini subscription) on 2026-12-15 at about 23:51 local,
  from the same prompts (published to the user as a prompt page) and the
  same three references. Gemini saved each as
  `Gemini_Generated_Image_*.jpeg` (kept in
  `assets/icons/source/sunwarden/new/`); Claude matched each file to its
  ability by what it shows and copied it to its icon id, otherwise byte for
  byte (the hashes below match the files in `new/`). Claude flagged the
  first Sun Tithe as reading like a hanging lamp with arrowheads rather
  than a drop feeding scales of armour; the user regenerated it at about
  23:56 from a tightened prompt (a free-floating drop with no stem; the
  shards scale-armour plates, not arrowheads). The first attempt stays in
  `new/` as `Gemini_Generated_Image_bs5u30bs5u30bs5u.jpeg` (SHA-256
  `1fb8de7c473865479b02cb790708c46f1fd524b7d5d8cbab3d7cd7bf2934a2e7`),
  unused.
- Claude looked at each master against the rejection checklist (none
  rejected but the first Sun Tithe) and on a 128/40 px contact sheet.
  Gemini output carries Google's invisible SynthID watermark. AI assistance
  does not establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/sunwarden/`;
  `agy`'s are 1024² JPEG, the web app's 2048² JPEG:
  `forge-hammer.jpg` `6ad9a5b311ae19896cffd85f36be196eba30b83d4f31ad541ed66e018a3aafad`,
  `anvil-blow.jpg` `39a2bc5dae811bbd26c06c69311c03a60ee5ff20a3fa7a7d6b8757379cd0d103`,
  `chainsweep.jpg` `bb6fb0d4b1b5e24ed447696ba2fddb4b16295fa34c2a84218201770b9b1753a6`,
  `searbrand.jpg` `202cbfad5d6f8e1dd43a964b5c07e5559a0b69b28f174a644bc2205687d3c177`,
  `molten-vigil.jpg` `316486bf89e3645c19bc4c640ea5ac60f096649363422b9def60e1a11d9dddca`,
  `crucible-blow.jpg` `9664c18e117572d743592650dced2fc1ca957b02ec9922dc0583ec82c88a9cec`,
  `sundown.jpg` `54465aeff6fa65e90b866504055cec0fbbca2ee35dd177e500fb1bdab0c2f06a`,
  `white-heat.jpg` `a325a5eba05603b83a9dacfee15775f0273bb90716894fbd095030c39c585f50`,
  `chainbite.jpg` `973b11185899fe93f7abd3cf2629cd0afc86ec4e91eeda0ba2ed536215556fcb`,
  `anvilfall.jpg` `cc0ea84a4a126f1646517f72e44aab2d427d4bf58373f37ecbd18d8b992416a6`,
  `kiln-flash.jpg` `02249d39d6c87b0ad5764d34188860d235d3d5c24c3f0c348a18b5e820599ddd`,
  `shackle-wrap.jpg` `ab5743b197ffc415f525a58a72e4ba1633a22ce9dfbf15b8210326837a36d180`,
  `hobbling-chain.jpg` `db7113a223e37c476904934ff465da58aa22463e779e843bc98852282b4a6daa`,
  `chain-haul.jpg` `73184b2e8fcd27eb5c04a197b7ab1d6928858941e53729909b124e8c11031d34`,
  `slagskin.jpg` `024953b418a5cfa7205b29167d89a52746b85237c17ed8c0bb1f4b026d7eef09`,
  `tempered-hide.jpg` `97d29da87099b95106f7810284951c39981a125c99f2c587385c2b4037d022f0`,
  `ember-mend.jpg` `7b68a45218ae9d45cbd6415ed3f034648e165b9c70477f06815ef98839c8d9e4`,
  `chainvault.jpg` `e9b83bca746123a426b072c1b97cd11744337d5f66db2b7fd3ca6c089a45e616`,
  `kindled-stride.jpg` `37803066ba7706f534954c2fb0ad30da102f497151d7b391ab298bf3001a12b3`,
  `slagburn.jpg` `a4921c62fe5dbad52193e5fec87ef2b989d39c656a8cd82419e98acfc0d35574`,
  `scour.jpg` `6b6cad32f8f26a5a3fc9eda4b43cd489c82e9843dd253235fa22b3d26d39d470`,
  `burn-clean.jpg` `e7940a01bab05acb8a967a8a4924d2f904f0d456ae9df5c360f4bde15f35167e`,
  `rescue-chain.jpg` `258d1c931954bcb65829a8e92badd01240146b59644d74b4c7b9968e48ed6fdd`,
  `hearthring.jpg` `9f057f3a7d8761dd1c07e90146eadbe568a880f1ad83243235ee7f876f66d10e`,
  `sun-tithe.jpg` `0076c48380e5b607c6c606c719ec71d222e12b45f95ebd2e61b54884b9d843dc`,
  `sunwarden-emblem.jpg` `b35b832b6853116f708431e7fb3ffc4a152b99ed952dabf01bbdb4632af717b7`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (whole square, any master size, straight to the linear-light downscale).
- **Notes from the review:** Tempered Hide's steam softens the shield's
  outline at 40 px; the emblem's flame is plain orange fire rather than
  white-gold sunfire; both accepted as they are, pending the user's review.
  Also seen on the 40 px sheet: Chainsweep's thin chain arcs rather than
  skimming level and is the faintest of the crimson set; Searbrand's brand
  is close to the symmetric star its prompt ruled out; White Heat glows hot
  at one end only, and that end may read as a gold ingot; Chainbite's two
  jaws close into a round shape; Shackle Wrap's chain coils look rust-red
  at the grip; Rescue Chain's chain is gold metal rather than blackened
  iron with a glow. Every icon paints its own ability's subject.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Nightblade icons (2026-12-13)

`assets/icons/spells/{paired-blades,twinfang-cut,quiet-severance,hollow-rend,moonless-hour,umbral-double,twilight-reel,dusk-verdict,from-the-dark,severed-word,hiltfall,shroud-the-eyes,nightburst,crescent-toss,pinned-shadows,become-the-dark,crossed-blades,feast-of-fear,shadeslip,draw-the-veil,moonrun,gloomscar,shade-pact,pall-of-night,nightblade-emblem}-{128,256}.webp`:
all 25 of the Nightblade's icons (its 22 abilities, the weapon attack
Paired Blades, the passive From the Dark and the class emblem), so **25 of
25 are painted and none are pending**; Break Free is shared and already
painted. These were not made with `agy` or `scripts/gen-image.sh`.

- **Generated** by the user, by hand, in the Gemini web app (Google Gemini
  image generation on the user's consumer Gemini subscription) on 2026-12-13
  between about 20:30 and 20:59 local. Each prompt asked for a square (1:1)
  image and came with the same three style references as the Gladiator's
  (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`). Claude wrote
  the prompts from the brief's template, word for word as in the Gladiator's
  parts 1 to 3 ("Square game ability icon, a hand-painted stylized fantasy
  digital painting with visible painterly brushwork, ... No text, no letters,
  no numbers, no runes, ... no border, no frame, no ring, no circle, no
  circular halo, no badge, no UI elements, no watermark, no characters or
  faces, no brown, no wood, no leather. ... Background: ... filling the whole
  square edge to edge, darkest toward the corners, soft mottled brush
  texture, no shapes or objects in it. Match only the painting style,
  brushwork, lighting and full-bleed framing of the reference icons; paint
  the new subject above, not theirs."), with (subject; light; ground):
  - Paired Blades (weapon attack): two short curved steel blades held in
    reverse grip, mirrored left and right, hilts high and points sweeping
    down and outward like a pair of fangs, apart and not crossing, each long
    and slender; pale silver moonlight glints along both edges; deep crimson
    (damage).
  - Twinfang Cut: two parallel curved slash marks of light raking
    diagonally from upper right to lower left like a pair of fang strikes,
    no weapon, a spray of fine steel sparks; two crisp pale silver-white
    slash trails; deep crimson.
  - Quiet Severance: a tall block of dark slate stone sliced cleanly through
    on a steep diagonal, the upper half sliding away, no weapon, the cut
    faces glowing; one bright red-white glow along the cut; deep crimson.
  - Hollow Rend: a dark iron breastplate with a ragged diagonal gash glowing
    from inside, black smoke seeping out and curling upward; deep violet
    glow and violet-black smoke; deep crimson.
  - Moonless Hour: a dark iron hourglass, its falling sand black smoke
    flecked with violet sparks, the bulbs going dark from the top, one last
    glint of moonlight on the glass; violet sparks and a cold moonlight
    glint; deep crimson.
  - Umbral Double: a pale steel curved dagger striking diagonally down from
    upper right to lower left, a second identical dagger of translucent
    violet-black shadow smoke following just behind it like an echo; pale
    steel glints and a violet glow in the copy; deep crimson.
  - Twilight Reel: a whirling open spiral of violet-black shadow smoke seen
    from above, laced with pale steel-silver blade trails, not closing into
    a loop; violet-black smoke and pale silver streaks; deep crimson.
  - Dusk Verdict: a single long curved blade raised point-up for a final
    blow, seen from below, a black silhouette against a blazing band of dusk
    light rising from the lower edge, no sun disc; a deep orange-to-black
    dusk glow; deep crimson.
  - From the Dark (passive): the front half of a curved short blade
    thrusting horizontally out of a wall of violet-black smoke on the left,
    point to the right, the steel lit by cold moonlight while its back half
    dissolves into the smoke; cold pale moonlight and violet-black smoke;
    deep crimson.
  - Severed Word: a long curling ribbon of glowing spell light like a spoken
    incantation, cut cleanly in two in the middle, the cut ends fraying into
    sparks, no writing or symbols on it; pale blue-white light fraying into
    white sparks; deep violet (crowd control).
  - Hiltfall: two heavy steel dagger pommels crashing together from left and
    right, the blades out of frame above, a jagged white impact flash and a
    shockwave of violet-black smoke; a jagged white-yellow flash; deep
    violet.
  - Shroud the Eyes: a black silk blindfold floating on its own, knotted at
    the back, its tails trailing into violet-black smoke, no head or face
    inside it; a pale lilac moonlight sheen and violet smoke; deep violet.
  - Nightburst: a burst of absolute black exploding outward from the centre
    in jagged spiky rays like a dark star, each ray rimmed with a thin edge
    of light, flecks of shadow flung outward; pale lilac-white rim light;
    deep violet.
  - Crescent Toss: a crescent-shaped polished steel throwing blade spinning
    in mid-air, one curved silver trail sweeping out behind it and hooking
    back, not closing into a loop; a silver-white trail with a faint
    frost-blue tint; deep violet.
  - Pinned Shadows: seen from directly above, a short dagger driven
    point-down into a ragged splash of violet-black shadow on pale stone,
    only its crossguard and pommel showing as a cross shape, shadow tendrils
    writhing around it and held fast; a moonlit glint on the hilt and violet
    light in the shadow; deep violet.
  - Become the Dark: a tall twisting pillar of violet-black smoke, two iron
    crossbow bolts passing straight through it untouched, nothing solid
    inside; a cold violet glow and pale glints on the bolts; dark slate
    blue-grey (defensive).
  - Crossed Blades: two steel daggers crossed in a bold X filling the
    square, a blow striking the crossing point from above and glancing off
    in sparks; amber-gold and white sparks; dark slate.
  - Feast of Fear: a dark iron goblet with a tall stem, wisps of pale violet
    mist spiralling down into its bowl, the liquid glowing as it fills; pale
    violet mist turning to a soft green-violet healing glow; dark slate.
  - Shadeslip: two tall narrow vertical rifts of black darkness, one large
    and near on the left, one small and far on the right, a ribbon of
    violet-black smoke arcing from the near rift into the far one; violet
    edges and smoke; deep teal (mobility).
  - Draw the Veil: an iron lantern whose flame is smothered by violet-black
    smoke pouring in through its panes, the last light going out; a dying
    pale gold flame swallowed by smoke; deep teal.
  - Moonrun: a trail of glowing footprints racing diagonally across dark
    stone from lower left to upper right, each step longer than the last,
    long streaks of moonlight trailing them; pale silver-white moonlight;
    deep teal.
  - Gloomscar: a small glass vial of glowing green healing light, a jagged
    violet-black crack across the glass, the glow leaking out and dimming; a
    bright green glow dimming at the crack; deep royal blue (team utility).
  - Shade Pact: two dark steel gauntlets clasping each other at the wrist, a
    thin thread of violet-black shadow wound round both wrists binding them,
    wisps of smoke rising; a violet glow along the thread; deep royal blue.
  - Pall of Night: a low bank of deep indigo mist rolling across dark stone,
    full of tiny faint pale stars, settling like a blanket, moonlight along
    its upper edge; faint starlight and soft silver moonlight; deep royal
    blue.
  - The emblem `nightblade-emblem`: an empty deep hood of dark slate-grey
    cloth seen from the front, its opening pure black shadow with nothing
    inside, no face or eyes, its lower edges dissolving into violet-black
    smoke, as a proud class emblem; a cold violet rim light along the hood;
    near-black cool blue-black night (the emblem ground).

  Gemini saved each image as `Gemini_Generated_Image_*.jpeg`; the
  orchestrator matched each file to its prompt by what it shows (they were
  saved in prompt order except From the Dark, Severed Word, Dusk Verdict and
  Twilight Reel, which came shuffled) and moved it to its icon id, otherwise
  byte for byte as saved (the hashes below match the user's files). Claude
  looked at each master against the rejection checklist (none rejected) and
  on a 128/40 px contact sheet. Gemini output carries Google's invisible
  SynthID watermark. AI assistance does not establish exclusive rights.
- **Masters** (2048² JPEG, gitignored), SHA-256, under
  `assets/icons/source/nightblade/`:
  `paired-blades.jpg` `cb761c2f3219ea3e3b464b8ca968e5e911dc94b32f9314b6cf26a94a6f417bf7`,
  `twinfang-cut.jpg` `23fe9df057a3ed6f14af35e2fefdbd2537ff8ea5c2f5d1602724d9294802ec66`,
  `quiet-severance.jpg` `f1d059054db216797290a33f66ab0626384878e37577916230b2fa8c02a9eb3b`,
  `hollow-rend.jpg` `a317009bd31a416535be188c3fe7896700c973fa661b072fc729d9637118934a`,
  `moonless-hour.jpg` `233fbaada41915e7caf5cefb5063c0ecd707dd8757c4ec92e11177ba51a01dbb`,
  `umbral-double.jpg` `fb24c0e069a9aac1dd38243570695ef277e55afcda241d508647ceb8bbd82c55`,
  `from-the-dark.jpg` `e6a8a2db0aa2e90be4bf71aca8c2596b7b7420af098012aa1fa246029e228723`,
  `severed-word.jpg` `4992bd81cf549821a2fa38a31f6c6ac252c4b4787cfe2266caf064e20c57eaa8`,
  `dusk-verdict.jpg` `fbe5e0d21b51400b0c402b9f504ce98c159331e6de33bdeb54fba14d7fd3e9ae`,
  `twilight-reel.jpg` `a52604207fac62aa4bffa316cd11d285f0016b07c6495551b0c3beaa3718ecde`,
  `hiltfall.jpg` `df02f47cea3dbefcf19d609ea7ff600349269da5d02ba23d953064420b892a32`,
  `shroud-the-eyes.jpg` `c44d27f3b39af91183f5ac84b202ea798b06353e40db394c45c860225895e8c4`,
  `nightburst.jpg` `12e3dfc67283907393e079976fc1e583eda595da1a05b5094adc67280dbf4c9d`,
  `crescent-toss.jpg` `4970dffc6acd7e0dde90477887422e21f7fc423879731bd00ac59ff7013c1c88`,
  `pinned-shadows.jpg` `45fb1f86203d451dc42633346e64929cc088a265fcceb6bad2ebad7f06c6c90e`,
  `become-the-dark.jpg` `a378cbc24d241ea31108fc73cc0a8731882843bae1c0375f34e512774a9afdcc`,
  `crossed-blades.jpg` `ed187d09cde481195b37c55fd1babb6b6da8fddd7c572c1aea5cdda358ae1e24`,
  `feast-of-fear.jpg` `d04e30a64d800885d9623a3d4a281a23a48e15ee186a5161aa9d84f607a89ad3`,
  `shadeslip.jpg` `636f2ec919396af0bee6d9c9caa9f092f622e40ca755602d8eae6807dfc5e623`,
  `draw-the-veil.jpg` `7cab999e73dbeccfac2b7520ef04eacb0f2bf4f03943150b93546b502978024d`,
  `moonrun.jpg` `74b60adc16a4f33032f3e62d8127bb48f91f5d790848ee1fdaf4e243d0e326a8`,
  `gloomscar.jpg` `36b19b0e81eb653153e24c3572c7b3ad32a8b835b8a20c256cb710cf1031ccbb`,
  `shade-pact.jpg` `f234b791947fd069186d640f4c3e3cb01d51c81d8aca33fc61252de6a5971eee`,
  `pall-of-night.jpg` `2c4748d2ab911ef31651600ae9c3ddab68dca12d364c9d9aecbe212894d45ec7`,
  `nightblade-emblem.jpg` `f2ab84117db682592b89d03158ddcdd1017a8e7a85d7921da225079d24337d53`.
- **Prepared** by `scripts/prepare_icons.py` as in the Gladiator's part 1
  (the 2048 px masters go straight to the linear-light downscale, with no
  resize step); `prepare_icons.py --check` finds all 54 masters.
- **Notes from the review:** Pinned Shadows paints what its prompt asked
  for, but the top-down hilt reads as an upright cross on a round patch of
  pale warm stone, so at 40 px it may read as a holy symbol or a grave
  marker rather than a pinned shadow. Pall of Night is a soft grey-violet
  mist on blue, the lowest-contrast icon of the set; its stars are a few
  faint specks that vanish below 128 px. Become the Dark (dark smoke on
  slate, thin bolts) and Draw the Veil (a busy lantern with a small flame)
  are busier at 40 px than the rest, and Hiltfall's two pommels read as
  clubs or fists. Gloomscar (a cracked vial of green light) is close to the
  Blight sample (a green-glowing glass vial), told apart by ground (blue,
  crimson); Feast of Fear's goblet has a green-violet glow too, while
  Hollow Rend's gash is violet, not green. Dusk Verdict paints its dusk
  glow as flames. Paired Blades, Umbral Double, Dusk Verdict and From the
  Dark are four blades on the crimson ground in four compositions.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Gladiator icons, part 3 (2026-12-13)

`assets/icons/spells/{vaulting-strike,serrated-draw,guardbreaker,champions-challenge,spectacle,gladiator-emblem,champions-guard}-{128,256}.webp`:
the last 7 of the Gladiator's 22 icons, so **22 of 22 are painted and none
are pending**. These were not made with `agy` or `scripts/gen-image.sh`.

- **Generated** by the user, by hand, in the Gemini web app (Google Gemini
  image generation on the user's consumer Gemini subscription) on 2026-12-13
  at about 19:46 local. Each prompt asked for a square (1:1) image and came
  with the same three style references as parts 1 and 2 (`test/clout.jpg`,
  `test/blight.jpg`, `shared/break-free.jpg`). Claude wrote the prompts: the
  brief's template from parts 1 and 2 ("Square game ability icon, a
  hand-painted stylized fantasy digital painting with visible painterly
  brushwork, ... No text, no letters, no numbers, no runes, ... no border, no
  frame, no ring, no circle, no circular halo, no badge, no UI elements, no
  watermark, no characters or faces, no brown, no wood, no leather. ...
  Background: ... filling the whole square edge to edge, darkest toward the
  corners, soft mottled brush texture, no shapes or objects in it. Match only
  the painting style, brushwork, lighting and full-bleed framing of the
  reference icons; paint the new subject above, not theirs."), with
  (subject; light; ground):
  - Vaulting Strike: a greatsword plunging point-down from above, seen from
    a low angle, cracked ground and sand bursting up beneath its tip;
    gold-white impact burst; deep teal (mobility).
  - Serrated Draw: the serrated saw-toothed back edge of a greatsword
    dragged across a piece of chain mail, leaving a ragged glowing red line;
    ragged crimson line; deep royal blue (team utility).
  - Guardbreaker: a greatsword point shattering a curved translucent pane of
    magic shield into glass-like shards; cool cyan light in the shards; deep
    royal blue.
  - Champion's Challenge: a steel gauntlet thrown down on the ground with a
    greatsword planted upright behind it, a fierce glow of defiance; fierce
    red and gold glow; deep royal blue.
  - Spectacle (passive): a single blazing iron torch raised high, showered by
    a burst of golden sparks and tossed red rose petals, like the tribute of
    a cheering arena crowd; golden sparks, firelight and red petals; deep
    royal blue.
  - The emblem `gladiator-emblem`: a greatsword planted point-down, a long
    coral-red crest plume streaming from its crossguard like a banner, as a
    proud class emblem; warm coral-red glow on the plume and a white glint on
    the blade; near-black cool blue-black night (the emblem ground).
  - Champion's Guard (reworked subject after part 2's rejection): a long
    two-handed greatsword held perfectly level and horizontal across the
    square like a barrier, seen face-on, with two other blades striking its
    edge from above and glancing off in bursts of sparks, the level blade
    spanning nearly the full width; white-gold glints and sparks; dark slate
    blue-grey (defensive).

  Three files were saved under each other's names; the orchestrator renamed
  them by what they show (the user's `champions-challenge.jpeg` is
  `guardbreaker.jpg`, `guardbreaker.jpeg` is `spectacle.jpg`, and
  `spectacle.jpeg` is `champions-challenge.jpg`), otherwise the files are
  byte for byte as saved (the hashes below match the user's files). Claude
  looked at each master against the rejection checklist (none rejected) and
  on a 128/40 px contact sheet. Gemini output carries Google's invisible
  SynthID watermark. AI assistance does not establish exclusive rights.
- **Masters** (2048² JPEG, gitignored), SHA-256, under
  `assets/icons/source/gladiator/`:
  `vaulting-strike.jpg` `13191df55961d0b4f9c8919f29f8fddecff4bc6bb5b952376338c2e1653dc53b`,
  `serrated-draw.jpg` `65ff18a187a3e10eb47dcd1175cac5dc65be0c425a0574f26fcaeaee16db5e41`,
  `guardbreaker.jpg` `bb751ab971d01626014bca795cca0f452f354d772a231341b64335018ff8b52f`,
  `champions-challenge.jpg` `2373860c1793b8fa4c4dfc249e0895887c85050ca3a12930b909cc123b749071`,
  `spectacle.jpg` `c653eb434216bdaa9ca469b666fb2630c89272ce0afdc5defe80d27f799f1a62`,
  `gladiator-emblem.jpg` `963a1f9f6c96ee084293395fd70e08c6b65ff8e1709a18f6eedf775b43fb4b12`,
  `champions-guard.jpg` `ead6979aea1ff4376d59ba5a5d11f562417db5266167fa6e601912c93875b4fa`.
- **Prepared** by `scripts/prepare_icons.py` as in part 1 (the script takes
  the whole square at any size, so the 2048 px masters go straight to the
  linear-light downscale, with no resize step).
- **Notes from the review:** Vaulting Strike's sword stands upright rather
  than plunging from a low angle, and with Champion's Challenge and the
  emblem it is a third vertical planted sword (their grounds and lights
  differ: teal and gold burst, blue and flames, night and the red plume).
  Champion's Challenge paints its glow as flames. Serrated Draw and
  Guardbreaker are cropped close (the blade runs off the frame) rather than
  centred at three quarters; both still read at 40 px. Champion's Guard's
  level blade spans about 85–90% of the width, and its three blades
  are busier at 40 px than the rest.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Gladiator icons, part 2 (2026-12-13)

`assets/icons/spells/{skull-ringer,heel-cutter,broadside,grit,victors-draught,headlong,unchained}-{128,256}.webp`:
7 more of the Gladiator's 22 icons, so 15 are painted. Same tool, settings,
style references and prompt template as part 1 (below); made by the
orchestrator rerunning the step d implementer's batch script unchanged after
the quota reset (2026-12-13, about 16:07–16:15 local), and checked by the
implementer against the rejection checklist and on a 128/40 px contact sheet.
Prompts (subject; light; ground):

- Skull Ringer: a sword hilt cracking against the side of an empty dented
  steel helmet, a jagged white-yellow impact flash and little dazed stars;
  white-yellow flash; deep violet (control).
- Heel Cutter: a greatsword edge slashing low across the heel of an armoured
  steel boot, a smear of bright red in pale sand beneath it; bright red
  slash; deep violet.
- Broadside: the broad flat of a greatsword swung sideways like a slamming
  door, a white shockwave of force and dust blasting away; white-blue
  shockwave; deep violet.
- Grit: a scarred, dented steel breastplate with a deep scratch, sparks
  glancing off it, unbroken; orange-gold sparks; dark slate (defensive).
- Victor's Draught: a battered pewter hip flask tilted up in salute, glowing
  golden liquid splashing from its mouth; warm gold with a healing shimmer;
  dark slate.
- Headlong: a greatsword carried low and level, rushing forward with long
  speed streaks and sand kicked up behind; pale teal-white streaks; deep teal
  (mobility).
- Unchained: an armoured steel boot striding forward, bursting through and
  snapping a tangle of thorny binding roots; bright teal-white light; deep
  teal.

Gemini output carries Google's invisible SynthID watermark. AI assistance
does not establish exclusive rights.

- **Masters** (1024² JPEG, gitignored), SHA-256, under
  `assets/icons/source/gladiator/`:
  `skull-ringer.jpg` `a1a65cff74901f5eeae0863e5398666aa9964c59a63801a662db23fd4875a6f7`,
  `heel-cutter.jpg` `d59b7b1a3528e9691a89deeeded24a16056889701e9920c4a0398998d86fcfd4`,
  `broadside.jpg` `e74927987fde7a8e30acac6b147e955353897bf9acd21f2953f5cd48fa0f4123`,
  `grit.jpg` `e330a4c43df9ea8defb78413acdb370c59622b6e2e5e7efeef9f73fbeb6991e6`,
  `victors-draught.jpg` `f21b0501f8125f98c1b913b763932fb551adb4410cd1b47901835389127d5f63`,
  `headlong.jpg` `93310e4ba10c3875800b0946e8c11c4f497f1f747c18c3b63b752d6f41e03a95`,
  `unchained.jpg` `b2950e5472ef7e081323cd2a94c30a3ebe750e952b8248f54b1531ee8165afbd`.
- **Prepared** by `scripts/prepare_icons.py` as in part 1.
- **Rejected:** Champion's Guard (prompt: a polished steel greatsword held
  crosswise as a barrier filling the square, glints and sparks where blows
  deflect; white-gold glints; dark slate). Painted as a diagonal sword with two
  glints: not held crosswise, so it does not read as a guard, and its
  silhouette repeats Two-Handed Arc's. Kept as
  `assets/icons/source/rejected/champions-guard-2026-12-13-attempt1.jpg`
  (SHA-256 `1d92b1ddbab42a1ec8b147d5bf43d15296478883aadaa25b811c814974e925b0`);
  one regeneration remains under the plan's retry rule.
- **Not generated (quota):** Vaulting Strike, Serrated Draw, Guardbreaker,
  Champion's Challenge, the passive Spectacle and the emblem `gladiator-emblem`
  failed with HTTP 429 again (reset about 4 h 50 min after 19:35 EST). With
  Champion's Guard, 7 of 22 are pending and show their text symbols. Their
  planned subjects follow the kit file's icon briefs (docs/classes/gladiator.md)
  rewritten to the brief (no figures or faces, no brown). Part 3, above,
  painted all seven.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Gladiator icons, part 1 (2026-12-13)

`assets/icons/spells/{two-handed-arc,sweeping-cut,crowd-pleaser,roar-of-the-stands,millwheel,decapitate,pommel-crack,fistful-of-sand}-{128,256}.webp`:
the first 8 of the Gladiator's 22 icons (Phase 3 Gladiator step d of the class
kits plan; [ADR 0120](../docs/decisions/0120-icon-ids-and-the-icon-pipeline.md)
as amended), painted to the brief in
[ART-PRODUCTION.md](../docs/ART-PRODUCTION.md) "Spell icons". `two-handed-arc`
is the weapon attack's icon (the class file's passive Two-Handed Arc).

- **Generated** by Claude (the step d implementer) on 2026-12-13 with
  `scripts/gen-image.sh`: Google Gemini image generation (Nano Banana) through
  the Antigravity CLI (`agy` 1.5.30, its image-generator subagent, default
  orchestrating model) on the user's Gemini subscription, authorised for this
  plan. One image per call, 1:1, with three reference images for style only
  (the sample masters `test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`,
  all from the same tool), the prompt ending "Match only the painting style,
  brushwork, lighting and full-bleed framing of the reference icons; paint the
  new subject above, not theirs." Every prompt is the brief's template with
  (subject; light; ground):
  - Two-Handed Arc: a heavy greatsword swung diagonally down with one long
    curved slash trail; pale white-gold trail; deep crimson (damage).
  - Sweeping Cut: a greatsword slashing sideways in a wide low sweep, trailing
    a fan of glittering pale gold sand; gold glitter and a white edge glint;
    deep crimson.
  - Crowd-Pleaser: a greatsword raised straight up for an overhead blow, seen
    from below, dark against a blazing burst; gold and white sunburst; deep
    crimson.
  - Roar of the Stands: a greatsword held point-up in triumph, wrapped in a
    rising swirl of gold dust; gold dust; deep crimson.
  - Millwheel: a greatsword spinning flat seen from above, sweeping a spiral
    whirlwind of flung pale sand; pale gold sand and white streaks; deep
    crimson.
  - Decapitate: an empty dented steel helmet from the side, a greatsword edge
    cutting level across its neckline with one thin scarlet line of light;
    deep crimson.
  - Pommel Crack: a greatsword's pommel smashing a small wisp of blue-white
    magic into sparks; blue-white sparks and a white flash; deep violet
    (control).
  - Fistful of Sand (made later the same day, 2026-12-13, when the
    orchestrator reran the implementer's batch script unchanged, before the
    quota ran out again): a spray of glittering golden sand flung at the
    viewer from a steel gauntlet at the lower edge, bursting into a blinding
    cloud; golden sand and a hazy glare; deep violet. Painted as an open
    steel gauntlet with the sand bursting from the palm; a thin strip of
    leather shows at the wrist (accepted: small, not brown-dominant).
  Each master was looked at against the rejection checklist (none rejected)
  and on a contact sheet at 128 and 40 px. Gemini output carries Google's
  invisible SynthID watermark. AI assistance does not establish exclusive
  rights.
- **Masters** (1024² JPEG, gitignored), SHA-256, under
  `assets/icons/source/gladiator/`:
  `two-handed-arc.jpg` `214127ff7acd5efb7cb8429951c87944e5a1f82ec4b2f7aca3cb8408770dcdd7`,
  `sweeping-cut.jpg` `f70df229009be5e844151422fa1764e30edd73196a6c0d1093e8d26866f06651`,
  `crowd-pleaser.jpg` `180031998d8977f4d05173024b76947451729a594f5b10c64857a54bb8b4fd9c`,
  `roar-of-the-stands.jpg` `934e6215697bf93705909c4b512b19ac609d465eba75c7867c28d6993f2b7211`,
  `millwheel.jpg` `310274685bf12f1ceb132081f15ab891ec4df8175ff2e79ccc1f842dbe7a4cad`,
  `decapitate.jpg` `e464240e4b6de388f445536c563a264e0e6d9b0b059da4ecdd8e6454b526d768`,
  `pommel-crack.jpg` `4bf7d292ffaedaf31470c8b7c71786f476f1bb2ca48c0127d59566fc97a32940`,
  `fistful-of-sand.jpg` `8c3abb8bd56aca64542c93d2a35c84ffd004a43cbf7914ece52e32137eeb654c`.
- **Prepared** by `scripts/prepare_icons.py`: the whole square, darkest tones
  lifted to palette `night-1`, Lanczos downscale in linear light to 128 px and
  256 px, WebP quality 90.
- **Not generated in part 1 (failures):** Skull Ringer failed twice (first
  call and one retry): the subscription's image quota was exhausted (HTTP 429
  `RESOURCE_EXHAUSTED`, reset in about 4 h 50 min). The rerun made Fistful of
  Sand, then hit the quota again. Part 2, above, painted most of the rest.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Spell icons: Break Free, Blight and Clout (2026-12-13)

`assets/icons/spells/{break-free,blight,clout}-{128,256}.webp`: the first
icons painted to the style brief in
[ART-PRODUCTION.md](../docs/ART-PRODUCTION.md) "Spell icons" (slice 2.1 of the
class kits plan, [ADR 0120](../docs/decisions/0120-icon-ids-and-the-icon-pipeline.md)):
Break Free (the shared ability, defensive ground), and the test class's Blight
(damage ground) and Clout (control ground).

- **Generated** by Claude (the slice 2.1 implementer) on 2026-12-13 with
  `scripts/gen-image.sh`: Google Gemini image generation (Nano Banana) through
  the Antigravity CLI (`agy` 1.5.30, its image-generator subagent, default
  orchestrating model) on the user's Gemini subscription, authorised for this
  plan. One image per call, 1:1, no reference image. Every prompt is the brief's
  prompt template with:
  - Break Free: one large broken iron shackle close up, its chain snapped with
    links flying apart; a pale white-gold flash at the break; a dark slate
    blue-grey ground. (Second attempt: the first, kept as
    `assets/icons/source/rejected/break-free-2026-12-13-attempt1.jpg`, read as
    grey on grey at 40 px.)
  - Blight: a cracked glass vial tipping over, poison vapour and drops pouring
    out; acid green glow; a deep crimson ground.
  - Clout: a heavy iron mace head smashing down, a concussion burst at the
    impact; white-yellow flash and sparks; a deep violet ground.
  Gemini output carries Google's invisible SynthID watermark. AI assistance
  does not establish exclusive rights.
- **Masters** (1024² JPEG, gitignored), SHA-256:
  `shared/break-free.jpg` `283b7742589ad14e2852830006c97de1f575aeb256775779c17b4265825166e3`,
  `test/blight.jpg` `90170345debb23a243fa72a0b3cc721ae04bd5d77e1236d7879f4ea188ee80f1`,
  `test/clout.jpg` `c5b52ce722f447d35f251a5173f78bd269c80157af2efdb010b5827e90866115`
  (under `assets/icons/source/`).
- **Prepared** by `scripts/prepare_icons.py`: the whole square, darkest tones
  lifted to palette `night-1`, Lanczos downscale in linear light to 128 px and
  256 px, WebP quality 90.
- **Status:** pending human review ([UI-REVIEW.md](../docs/UI-REVIEW.md)).

## Spell icons: Pulse, Rift Bolt, Quell and Mend (2026-11-26)

`assets/icons/spells/{pulse,rift-bolt,quell,mend}-{128,256}.webp`: the action
icons of the four current spells, shown in action slots, the spellbook and the
drag preview.

- **Generated** by the user with Google Gemini, model Neon 4 on a Gemini Pro
  plan, on 2026-11-26, one icon per image, from the briefs: Pulse, an electric-blue sphere bursting outward with
  jagged lightning spikes; Rift Bolt, a violet arcane bolt tearing out of a
  rift in space; Quell, a glowing pale-cyan spell sigil shattered by a steel
  blade; Mend, cupped hands holding a swirling orb of green-gold healing
  light. The user states that the Pro plan licenses this output for
  commercial use (recorded 2026-11-27). Gemini output carries Google's
  invisible SynthID watermark. AI assistance does not establish exclusive
  rights.
- **Masters** (2048² JPEG, kept out of Git in the gitignored
  `assets/icons/source/`; since 2026-12-13 copied unchanged to
  `plaguedoctor/{pulse,rift-bolt,quell,mend}.jpg`, the paths the icon
  pipeline read, ADR 0120; since the PlagueDoctor got its own kit
  (2026-12-14) the four belong to the `test` class, so the pipeline reads
  them from `test/` and the copies must move there before the next run),
  SHA-256:
  `spell-pulse.jpg` `393355f52f45d406878155788fd8e8938cd214f91b06fa77474ef53e04e5d56e`,
  `spell-riftbolt.jpg` `34c90035104874293d947b261ce05c8c7ed08c7af965ec631af84a23713fd937`,
  `spell-quell.jpg` `344182bf1f160f2411a1c256d28d5ed1643651114c5b40ba32f16473b2add5d2`,
  `spell-mend.jpg` `c451f73ddd53007f4a2aaa973498de5aef392a77e80165248ef0462c1a9196e2`.
- **Prepared** by `scripts/prepare_icons.py`: square crop around the bright
  core (Mend: a hand-picked 1500 px crop centred on the orb), black ground
  lifted to palette `night-1`, Lanczos downscale in linear light to 128 px and
  256 px, WebP quality 90.
- **Status:** placeholders until the user accepts them in the browser
  ([ADR 0052](../docs/decisions/0052-art-scope-and-quality-bar.md)).
- Also in `assets/icons/source/` and unused: `icons1.jpg` and `icons2.jpg`,
  two 10 × 10 sheets of generic fantasy icons from the same model and plan
  (2026-11-26).

## Human male kit rebuilt from a Meshy model (2026-11-24)

`assets/characters/kits/meshy-human-male/` (`meshy-human-male.glb`, `kit.json`):
the finished human male of [ADR 0053](../docs/decisions/0053-finished-character-kits.md),
built at the user's request for a base body with separate customizable pieces.
The 7.4 MB file is tracked in Git at the user's request (its opaque textures
are embedded as JPEG since 2026-11-25; it was 13.9 MB as PNG). It is built by
[scripts/finished_kit](../scripts/finished_kit/README.md).

- **Shape and paint:** generated by the user with Meshy (Pro plan) on
  2026-11-23 from their own front, side and back concept images, exported as a
  detailed model and a retopologized, rigged model. Skin under the painted
  clothing is the model's own painted shading re-coloured with its skin tones;
  no other image generation was used. Meshy states paid-plan output is under a
  private commercial licence; confirm the terms before shipping.
- **Topology, UV layout, skin weights and face shapes:** the MakeHuman base
  mesh, `game_engine` rig weights and face targets as distributed with the MPFB
  Blender extension (2.0.18), which the MakeHuman and MPFB projects publish as
  CC0. Confirm those terms for the rig and weight files before release. No
  MakeHuman skin, hair or clothing is used, and none of MPFB's code ships.
- **Clips:** the ten clips of the previous Meshy kit, which were Quaternius
  UAL1 (CC0) and the repository's strafes (MIT) plus Meshy's "Running", hand
  edited by the user in Blender. Only the pelvis height was rescaled.
- **Swept-back hairstyle (`Hair_SweptBack`):** generated with Meshy (Pro
  plan) on 2026-11-24. The concept is a `nano-banana-2` image edit in Meshy
  (task `01a21076-4c0e-70e4-9cfd-b76e2b93895c`) of front, side and back renders
  of this kit's own bald head, made by `hair_refs.py`; the 3D bust is Meshy 7.1
  multi-image to 3D with the meshy-7 texture at 4K (task
  `01a21079-4936-771e-84fe-0854449eeb7b`), 36 credits in all. The offline
  pipeline (`hair_fit.py`, `hair_cut.py`, `hair_low.py`, `hair_tex.py`) cut
  the hair out of the bust, reduced it to 7,595 triangles with new UVs, moved
  the paint across and made it grey for tinting. Same licence terms as the
  body.
- **Close crop, tied back, full beard and handlebar beard (`Hair_CloseCrop`,
  `Hair_TiedBack`, `Beard_Full`, `Beard_Handlebar`):** generated the same way
  on 2026-11-24, from the same three renders: `nano-banana-2` concept edits
  (tasks `01a2109c-de1e-744f-a3ec-73d5a8e6cbe8`,
  `01a2109c-ea33-7586-b4c9-2f0cfa9218f1`,
  `01a2109c-f6c3-74e8-9704-3abf411d2c3a`,
  `01a2109d-0203-7223-8cc3-c93c70ae6aa1`) and Meshy 7.1 multi-image to 3D
  with the meshy-7 texture at 4K (tasks
  `01a210a5-4a72-74dc-9bd5-222e5d5e722d`,
  `01a210a5-5103-7559-9aa4-4a81959721f6`,
  `01a210a5-5b0b-72be-b9ce-34754a3440df`,
  `01a210a5-63e8-714a-b235-b34822e8b0fa`), 144 credits in all. The
  handlebar beard is the "goatee and moustache" concept as it came out, kept
  at the user's request. These were cut out by where Meshy painted hair
  (approved by the user). Same licence terms as the body.
- **Stubble (`Beard_Stubble`):** made by `stubble.py` from the full beard's
  footprint on the skin; no generation.
- **Iris and brow textures, eyes, trunks, sockets and regions:** made by the
  offline pipeline. The eye white and the brow shapes come from the Meshy paint.
- **Tools:** Blender 5.3 and Python (NumPy, SciPy, libigl, OpenCV). Anthropic
  Claude Fable 5.2 (Claude Code) wrote the pipeline, the build and client
  changes and this entry.
- **Ear fold (2026-12-17):** an `EarFold` morph target on `Body_Head`, made
  by `ear_fold.py` from the kit's own head (no generation), and
  `earFold: {node: "Body_Head", target: 3}` in `kit.json`. The game sets it
  while a head piece is worn. Nothing else in the files changed: every other
  mesh, texture, skin, clip and material is the same data as before; only
  `Body_Head` gained the fourth morph target (on its three primitives), its
  weights list and target names grew by one, and `kit.json` gained `earFold`.
  Anthropic Claude Opus 5.5 (Claude Code) made the change.

The user reviewed the bald kit in the browser and accepted it on 2026-11-24.
The user reviewed the swept-back hairstyle in the browser and approved it on
2026-11-24. The user accepted the other hairstyles, the beards and the
stubble on 2026-11-25 after two rounds of fixes; the last fix (the ponytail
clearing the back) awaits their browser check. AI assistance does not
establish exclusive rights.

## Human female kit built from Meshy models (2026-12-17)

`assets/characters/kits/meshy-human-female/` (`meshy-human-female.glb`,
`kit.json`): the finished human female of
[ADR 0053](../docs/decisions/0053-finished-character-kits.md), installed
as built by [scripts/finished_kit](../scripts/finished_kit/README.md) with the
separate head of the body fitter (`scripts/bodyfit`,
`bodies/human-female-head.yaml`) into
`~/pitborn-art/bodyfit/human-female-head/kit/`. The file is tracked in Git
like the male's (8.8 MB when installed).

- **Body shape and paint:** Meshy (Pro plan) multi-image to 3D, task
  `01a28178-796a-704d-9adb-c69c83b9e912` (2026-12-16), from front, side and
  back concept images in the art workspace
  (`character-sheets/human/female/`). She keeps her painted top.
- **Head:** a separate bust, Meshy multi-image to 3D (latest geometry, meshy-7
  texture at 4K), task `01a28219-47ba-735f-9e57-32e56e959769`, from front,
  side and back views; `nano-banana-pro` image edits
  `01a28218-587e-7544-add8-642e0f3f3851` and
  `01a28218-63e0-700e-a885-7b6493075062` made from the same concept images
  (recorded in the art workspace's `head_v1/PROVENANCE.txt`). The bust's
  shoulders and painted neckline are cut off and the head is fitted onto the
  kit's layout.
- **Topology, UV layout, skin weights, face shapes, skeleton, sockets and
  clips:** exactly the human male kit's (`layout_from: human-male`), so the
  same terms as his MakeHuman/MPFB (CC0), Quaternius UAL1 (CC0), repository
  (MIT) and Meshy parts apply; see the male kit above.
- **Hairstyles:** below.
- **Tools:** as for the male kit. Anthropic Claude Opus 5.5 (Claude Code)
  wrote the fitter, the pipeline changes and this entry.

Meshy states paid-plan output is under a private commercial licence; confirm
the terms before shipping. The user has not yet reviewed her in the browser.
AI assistance does not establish exclusive rights.

## Human female hairstyles (2026-12-17)

Four hairstyles for the human female kit (`Hair_Braid`, `Hair_Bob`,
`Hair_Pixie`, `Hair_Bun` in `meshy-human-female.glb`), made the way the male's
were, by [scripts/finished_kit](../scripts/finished_kit/README.md). She has no
beards, at the user's choice. The sources and build are under
`~/pitborn-art/human-female-hair/`.

- **Concepts:** `nano-banana-2` multi-view image edits in Meshy (Pro plan),
  6 credits each, of front, side and back renders of her own bald head (a copy
  of `hair_refs.py` with the brow layer hidden): braid
  `01a282a6-c650-7530-93b2-b8c783dedb9b` (one thick braid down the upper
  back), bob `01a282a6-d3d0-74d9-9375-1fe44821527d` (chin-length, side part),
  pixie `01a282a6-e168-75ae-9bfe-7b77575b232d` (short tapered sides, swept
  top) and bun `01a282ab-685e-73ea-91f4-eb84c64034e7` (deep side part,
  sweeping fringe, one large round bun high on the back). The prompts follow
  the male hair template. The bun was described in words from the user's
  request; no outside image was used as a reference. The user accepted all
  four concepts on 2026-12-17.
- **3D busts:** Meshy 7.1 multi-image to 3D with the meshy-7 texture at 4K,
  30 credits each, from the concepts: braid
  `01a282ae-45da-7703-8ca2-7efdefd780e3`, bob
  `01a282ae-4d8b-75e0-8940-af225d50b188`, pixie
  `01a282ae-549f-7799-a52f-8f0b722692d6` and bun
  `01a282ae-5bc4-71fc-a90c-50552c2323a9`; 144 credits for the concepts and
  busts together.
- **Game pieces:** the offline pipeline (`hair_fit.py`, `hair_cut.py`,
  `hair_low.py`, `hair_tex.py`, settings in `bodies.py`) cut each style out of
  its bust (the braid, bob and pixie by where Meshy painted hair, the bun by
  shape), carved it clear of her skin and of any ear it leaves showing,
  reduced it with new UVs (braid 7,599, bob 7,558, pixie 7,598 and bun
  7,599 triangles), baked a normal map, moved the paint across and made it
  grey for tinting by hair colour. The braid's hanging part follows her neck
  and upper back rather than the head. No other generation was used. Same
  licence terms as the male kit's Meshy output.
- **Rebuild, 2026-12-17 (no new generation, no credits):** at the user's
  review, the hairlines are feathered (cut along a smoothed line, no notches),
  each style has a hair-coloured scalp layer under it so partings and gaps
  read as hair (the bun's parting showed bare scalp), the bob is tucked behind
  her left ear instead of carved around it (it left a tuft on the ear and a
  dark gap behind it), and the bob and braid are baked at 2048 (31 and 40
  px/cm; pixie and bun stay at 1024, 23 and 19 px/cm). Each piece, scalp
  layer included, stays under the 8,000-triangle piece budget of ADR 0053:
  braid 7,779, bob 7,758, pixie 7,846 and bun 7,847. The
  kit's head also has the `EarFold` morph target (as the male's, above).
- **Tools:** Blender 5.3 and Python (NumPy, SciPy, libigl). Anthropic Claude
  Opus 5.5 (Claude Code) made the pieces, the pipeline changes and this entry.

The user has not yet reviewed the styles on the kit in the browser. AI
assistance does not establish exclusive rights.

## Gladiator greatsword (2026-11-25)

`assets/weapons/gladiator-greatsword/gladiator-greatsword.glb`: the two-handed
sword of the Gladiator slice, held in the finished kit's right-hand socket.

- **Generated** with Meshy (Pro plan) on 2026-11-25 from a concept by the user's
  brief: a `nano-banana-2` text-to-image concept (task
  `01a2114c-5466-7686-b57c-83a640130a48`), then Meshy 7.1 image to 3D with the
  meshy-7 texture at 4K (task `01a2114f-39fe-758f-b5c6-4a0f35adc52b`), 36
  credits. Same licence terms as the kit (Meshy paid-plan output; confirm the
  terms before shipping).
- **Finished** offline by `scripts/finished_kit/weapon.py` (scaled to 1.35 m,
  blade and grip thinned to game proportions, placed in the grip socket's
  frame), `hair_low.py --by-normal` (5,000 triangles, new UVs, normal map baked
  from the dense model), `hair_tex.py --colour` and `weapon_build.py` (JPEG
  textures, 0.67 MB).
- **Tools:** Blender 5.3 and Python. Anthropic Claude (Claude Code) wrote the
  pipeline and this entry. AI assistance does not establish exclusive rights.
- **Glow part marked** on 2026-12-21 (ADR 0150, amended) by
  `scripts/weapons/mark_glow.py` in headless Blender 5.3: the whole blade, from
  the crossguard's top to the tip (1,369 of the 5,000 triangles), split off as
  the root's child node `Glow` with the same material. No face copied or moved;
  the textures are the same bytes; normals within 0.0015 of before (Blender's
  glTF round trip). Anthropic Claude Opus 5.5 (Claude Code) did the marking.
- **Marked again** on 2026-12-26 (ADR 0200): a few triangles of the blade's foot
  left with the guard are in the `Glow` part (1,460 of the 5,000). Nothing copied
  or moved. Anthropic Claude Opus 5.6 (Claude Code) did the marking.

The user reviewed it in the browser, held and sheathed, and accepted it on
2026-11-25.

## Moonlit Voidblade (2026-12-18)

`assets/weapons/moonlit-voidblade/moonlit-voidblade.glb`: the Nightblade's
curved dagger, held as a pair (the same model in both hands' sockets).

- **Generated** with Meshy by the user on 2026-12-18 and supplied as a textured
  Blender file (414,594 triangles, 4K base colour and normal map). The prompt
  and task id are not recorded here. Same licence terms as the greatsword
  (Meshy paid-plan output; confirm the terms before shipping).
- **Reduced** to 5,000 triangles in Blender 5.3: the small relief of the grip
  and guard was smoothed on a guide copy before the collapse, so the triangles
  went to the outline; new UVs (xatlas); base colour and normal map baked from
  the supplied model with the EL4CTEO `blender-texture-baking` skill (MIT) at
  2K, halved to 1K. The mean distance to the supplied surface was under 0.1% of
  its length. Generated roughness and metallic maps are not used in the game.
- **Placed** by `scripts/finished_kit/weapon_place.py` (`--length 0.57 --grip
  0.145,0.335 --grip-width 0.76`): scaled to 0.57 m, the grip thinned to what a
  fist closes around, in the grip socket's frame, JPEG textures, 0.90 MB.
- **Tools:** Blender 5.3 and Python. Anthropic Claude Opus 5.5 (Claude Code) did
  the reduction, wrote the placing script and this entry. AI assistance does not
  establish exclusive rights.
- **Glow part marked** on 2026-12-21 (ADR 0150, amended) by
  `scripts/weapons/mark_glow.py` in headless Blender 5.3: the whole curved blade,
  from the guard's hub to the tip, its crescent base between the guard's horns
  included and the horns left out (690 of the 5,000 triangles), split off as the
  root's child node `Glow` with the same material. No face copied or moved; the
  textures are the same bytes; normals within 0.0003 of before. Anthropic Claude
  Opus 5.5 (Claude Code) did the marking.
- **Marked again** on 2026-12-26 (ADR 0200): the blade's foot, which showed as a
  ragged strip of steel under an infusion, is in the `Glow` part down to the
  crease where it meets the guard (742 of the 5,000 triangles). Nothing copied or
  moved. Anthropic Claude Opus 5.6 (Claude Code) did the marking.

The user accepted the reduced model beside the original on 2026-12-18, and the
same day in the game, asking only that the sheathed pair sit closer to the back.

## Sunwarden Hammer (2026-12-27)

`assets/weapons/sunwarden-hammer/sunwarden-hammer.glb`: the Sunwarden's
two-handed hammer, held in the right hand's socket.

`assets/textures/infusions/carved-sunwarden-hammer.png`: the map of its
carving that infusions are set into (depth, distance from the emblem, distance
from the nearest crack), baked by `scripts/weapons/carve_map.py` from the same
two models; the cracks are drawn by that script. No other source.

- **Generated** with Meshy's web agent by the user on 2026-12-27 (Ultra plan,
  agent credits) from a concept picture made with Meshy's `nano-banana-pro`
  (task `01a2b6b7-6110-76a1-a967-764ee4e69774`): 477,234 triangles, 4K colour,
  metal, roughness and normal maps. The web agent's task id is not recorded.
  Same licence terms as the greatsword (Meshy paid-plan output; confirm the
  terms before shipping).
- **Built** by `scripts/weapons/build_sunwarden_hammer.py` in headless Blender
  5.3: the 9 degree lean taken out, scaled to 1.12 m, the haft thinned by a
  quarter, the cloth strip turned to hang down the haft, about 5,300 triangles
  with new UVs, colour and normals baked at 2K and halved to 1K. The metal and
  roughness maps are not used in the game. The head is a piece of its own and
  is the `Glow` part (ADR 0150).
- **Tools:** Blender 5.3 and Python. Anthropic Claude Opus 5.6 (Claude Code)
  wrote the script and this entry. AI assistance does not establish exclusive
  rights.

## Class weapons (2026-12-27)

`assets/weapons/<id>/<id>.glb`, held in the right hand's socket:

| Id | Raw model (`Meshy_AI_..._20261227_image-to-3d-texture.glb`) | Concept picture |
|---|---|---|
| `necromancer-scythe` | `Necromancer_Scythe`, 360,108 triangles | `6-necromancer-scythe.png` |
| `tidesinger-bell-staff` | `Tidesinger_Bell_Staff`, 405,662 | `2-tidesinger-bell-staff.png` |
| `wildkeeper-crook` | `Wildkeeper_Crook`, 441,252 | `3-wildkeeper-crook.png` |
| `plaguedoctor-vial-cane` | `Plague_Doctor_Cane`, 290,716 | `4-plaguedoctor-vial-cane.png` |
| `bloodbinder-needle` | `Bloodbinder_Needle`, 261,612 | `5-bloodbinder-needle.png` |
| `riftcaller-split-staff` | `Riftcaller_Split_Staff`, 185,728 | `7-riftcaller-split-staff.png` |

- **Generated** with Meshy's web agent by the user on 2026-12-27 (Ultra plan,
  agent credits) from the approved concept pictures, with 4K colour and normal
  maps and a 2K metal and roughness map. The task ids of the models and of the
  concept pictures are not recorded here. Same licence terms as the greatsword
  (Meshy paid-plan output; confirm the terms before shipping). Raw models are
  kept outside the repository.
- **Built** by `scripts/weapons/build_class_weapons.py` (one function each, on
  the shared steps of `weapon_parts.py`) in headless Blender 5.3: set in the
  hand socket's frame, shafts as thick beside their heads as in the concepts and
  drawn in to about 52 mm where the hand holds them, about 5,000 triangles with
  new UVs, colour and normals baked at 2K and halved to 1K. The metal and
  roughness maps are not used. Changed against the raw model: the scythe's and
  the split staff's blades are thinned and made anew from their outlines, and
  the scythe's cloth hangs down the haft; the bell hangs from the crown of the
  hook, and the hook's bare belt has its neighbour's wood; the needle's loose loop of cord is made anew, short
  and stiff and with two knots, on the side away from the hand, and its eye made
  whole from one clean quarter; the crook's wrap keeps its full relief, and tufts
  of moss are raised on its wood, and its curl is drawn together to 68 % (56 cm wide
  before, 39 cm now, the staff 160 cm and now 143 cm long), its wood there to 76 %; the cane's
  vial is a quarter narrower, for the concept's proportion.
- **Glow parts** (ADR 0150): scythe blade; hook and bell; the crook's curl; vial
  and cage; the needle's blade; both split blades.
- **Carving maps** (ADR 0209) `assets/textures/infusions/carved-<id>.png` for the
  three thick ones, by `scripts/weapons/carve_map.py -- WORK.blend HIGH Glow ID`:
  - bell staff, from the bell's mouth band: HIGH `"high+high Glow"`,
    `--seat about=y,0,0.136,0.085 y=0.345,0.386 floor=1 jag=0.010 whole=1.47`,
    LOW `tidesinger-bell-staff+Glow`: a map of the whole staff
  - crook, from the inside of the curl: HIGH `high`,
    `--seat about=x,0.636,-0.0054,0.116 floor=1 jag=0.012 whole=1.15`,
    LOW `wildkeeper-crook+Glow`: a map of the whole staff
  - cane, from the glass: HIGH `high`,
    `--seat about=y,0,0,0.0536 y=0.100,0.296 floor=1`
- **Tools:** Blender 5.3 and Python. Anthropic Claude Opus 5.6 (Claude Code)
  wrote the scripts and this entry. AI assistance does not establish exclusive
  rights.

## Shared universal strafe clips (2026-11-14)

`assets/animations/universal-strafes.glb`: two new in-place lateral cycles,
authored in Blender 5.3.0 Release Candidate via Blender MCP with OpenAI GPT-6.1
Sol assistance. The user requested missing left/right strafes that are
universal/shareable across bases, outfits and races, using neutral names.
Source rig and single baseline idle pose: Quaternius Universal Animation
Library 1 Standard, **CC0 1.0**. New gait curves and tiny skin carrier are
**MIT** with a notice alongside the library and in the production build.
No existing asset's license is changed.

The library contains only the shared 65-joint reference skeleton, two cycles
and a three-vertex carrier—no human, outfit, race or texture data, and no
proprietary game animations or motion capture. The authoring script scales
analytic leg poses to reference limb lengths and bakes ordinary glTF keys.
Source mannequins/downloads are not modified. No QAL race data is redistributed.
See [reuse instructions, hash, provenance and validation](animations/README.md).

### Weapon moves (2026-12-18)

`assets/animations/weapons/meshy-human-male.glb` and `meshy-human-female.glb`: one dagger slash each, whole and from the waist up, on the finished kits' own skeletons, no mesh. **Motion: Meshy animation library, preset 219 "Right-hand Sword Slash"**, generated on the user's paid plan for this project's Meshy-made human female; chosen by the user, who decided to publish it here. Not original motion and not MIT. Fitted and retimed by `scripts/blender/motion_clips.py` (Anthropic Claude Opus 5.5 assistance). Meshy's terms do not state outright whether a library move may be published as a file of its own: see [the weapon moves' README](animations/weapons/README.md) and [ADR 0139](../docs/decisions/0139-weapon-swings-from-captured-moves.md). Posture reworked with the user on 2026-12-19 ([ADR 0140](../docs/decisions/0140-hands-that-hold-the-weapon.md)). Since 2026-12-20 the female's is **preset 202 "Weapon Combo 1"** of the same library, on the same terms, reworked by `scripts/blender/power_slash.py` ([ADR 0144](../docs/decisions/0144-a-slash-with-weight.md)); the skin weights of her shorts were evened by `scripts/finished_kit/hips.py`.

### Mended human kits and weapon holds (2026-12-19)

Both `assets/characters/kits/meshy-human-*/*.glb` were changed in place by `scripts/finished_kit/mend.py`: skin weights and normals round the shoulders, and the painted hem of the female's top. No new source: the paint is computed from the kits' own textures. `assets/data/weapon_holds.toml` is computed by `scripts/finished_kit/weapon_hold.py` from the kits and the Moonlit Voidblade. Both scripts were written with Anthropic Claude Opus 5.5 assistance; MIT.

### Stances and the female's face (2026-12-19)

`assets/animations/pairs/meshy-human-female.glb`: dagger cuts with both hands in turn, whole and from the waist up, on the finished kit's own skeleton, no mesh. Motion: Meshy animation library, preset 202, as the female's slash above; the left arm's cut and the ways between were posed as code with Anthropic Claude Opus 5.5 assistance, 2026-12-20, under the user's corrections in Blender. See `assets/animations/pairs/README.md` (ADR 0145).

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/side_run.py`, 2026-12-22: `Strafe_Left` and `Strafe_Right` are now computed from its own `Move_Forward`, with that clip's origin and terms (ADR 0173). No new source; Anthropic Claude Opus 5.6 assistance, accepted by the user in Blender.

`assets/animations/runs/meshy-human-female.glb`: her runs ahead, backwards and to both sides with a dagger in each hand, on the finished kit's own skeleton, no mesh. Legs, hips, spine and head are the kit's own `Move_Forward`, `Move_Backward`, `Strafe_Left` and `Strafe_Right`, with their origin and terms; the arms are computed by `scripts/finished_kit/dagger_run.py` from theirs, and backwards from her stance with both daggers drawn, 2026-12-22, with Anthropic Claude Opus 5.6 assistance, and accepted by the user in Blender. No new source; the new curves are MIT. See `assets/animations/runs/README.md` (ADRs 0172 to 0174). Also her jumps with daggers and with empty hands (`Dagger_Jump_*`, `Rest_Jump_*`, ADR 0175), posed as code from her stances `Dagger_Out` and `Dagger_Away` by `scripts/finished_kit/jump.py`, same date, assistance and terms.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/jump.py`, 2026-12-22: `Jump_Start` and `Jump_Land` are a new jump (ADR 0175) posed as code from the kit's own `Idle`, with that clip's origin and terms, with Anthropic Claude Opus 5.6 assistance under the user's corrections in Blender. No new source; the new curves are MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/backpedal.py`, 2026-12-22: `Move_Backward` is a new walk backwards (ADR 0174), its body and legs posed as code with Anthropic Claude Opus 5.6 assistance under the user's corrections in Blender, its arms and hands from the kit's own `Idle`, with that clip's origin and terms. No new source; the new curves are MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/slim.py`, 2026-12-22: arms and legs drawn in, and the muscles in the skin's and the shorts' colour and relief softened (ADR 0178). Computed from the kit's own mesh and textures, which keep their terms; no new source. Anthropic Claude Opus 5.6 assistance, chosen by the user in Blender. The same day `scripts/blender/even_stand.py` changed the stances in `assets/animations/stances/meshy-human-female.glb` to an even stand, computed from the accepted poses; MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/bends.py`, 2026-12-22: skin weights at armpits and elbows, and elbows up to 1 cm fuller, computed from the kit's own mesh (ADR 0179). The same day `scripts/finished_kit/jump.py` replaced `Jump_Start`, `Jump_Land` and `Jump` (now the loop of a long fall) in it, and `dagger_run.py` the jumps in the library of runs, with `Dagger_Fall` and `Rest_Fall` new there: posed as code from the user's own drawing, with Anthropic Claude Opus 5.6 assistance, accepted by the user in Blender. No new source; the new curves are MIT.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/muscle.py`, 2026-12-22: a morph target `Muscle` on ten body pieces (ADR 0183), computed from the kit's own earlier mesh and relief and from seven shapes of the MPFB Blender extension 2.0.18 (`universal-female-` and `universal-male-young-maxmuscle-averageweight`, `l-`/`r-upperleg-muscle-incr`, `l-`/`r-lowerleg-muscle-incr`, `torso-muscle-dorsi-incr`), which the MakeHuman and MPFB projects publish as CC0. Anthropic Claude Opus 5.6 assistance; no generator was used. The human kits' `Brows_*` materials carry the tint `brows` (ADR 0181); no texture or model changed for it.

**Replaced by the entry below (ADR 0188).** Human female hairstyles (ADR 0182, 2026-12-23): `Hair_Braid`, `Hair_Bob`, `Hair_Pixie` and `Hair_Bun` are cut anew from the four busts generated in Meshy on 2026-12-17. `Hair_Ponytail` (the braid's combed hair, the bob's locks, a tie made in code), `Hair_Crown` (the braid's combed hair and its braid) and `Hair_LongLoose` (the bob, lengthened) are derived from the same busts. No new generation or third-party source. The `Hair_Scalp` stroke texture is drawn by `scripts/finished_kit/hair_edges.py` (removed since, ADR 0188). Anthropic Claude Opus 5.6 assistance and Blender 5.3.

Human female hairstyles (ADR 0188, 2026-12-23): `Hair_Waves`, `Hair_SideShave`, `Hair_Dreads`, `Hair_Shag`, `Hair_Mohawk`, `Hair_HighTail` and `Hair_LowBun` in `meshy-human-female.glb` replace the seven of ADR 0182. Each is cut from its own bust, generated with Meshy (Pro plan, 270 credits). Fitted, cut, reduced, unwrapped (xatlas) and painted by `scripts/finished_kit/hair_fit.py`, `hair_build.py` and `hair_install.py`; the painted scalp layer uses the kit's own head triangles. No other sources.

- Reference: refs/head_{front,side,back}.png, renders of the kit's own bald head (`scripts/finished_kit/hair_refs.py`). No outside image used.
- Concepts, nano-banana-2 multi-view image edits, 6 credits each: side shave 01a2a1e8-3c91-7138-a25b-373bef0a211e, then hair off the eye 01a2a1eb-73b9-7328-ac19-d9eee322fc33 (used); dreadlocks 01a2a1e8-4a56-7144-ac19-48464d7beaa5; long waves 01a2a1e8-5305-7095-9b3e-c6631d745dbc; shag 01a2a1e8-5d4a-7270-a800-c25deb82aff7, then calmer 01a2a1eb-7cfe-7740-af27-3b795fe1b86d (used); braided mohawk 01a2a1e8-68d8-765e-9db0-f95e32b98e29; high ponytail 01a2a1e8-74d7-74d9-9bb7-c7c792ff890d; big curls 01a2a1e8-8007-73ac-bf1f-43ee8864a17c (not chosen); low bun 01a2a1e8-8ba0-75f4-a69b-4f96b8195dd8.
- Chosen by the user: all but the curls. Sheets with two heads were cut apart (`split.py`, likewise not kept).
- Busts, Meshy 7.1 multi-image to 3D with the meshy-7 texture at 4K, 30 credits each: dreads 01a2a1eb-83ec-75a6-bb89-27e378ca7b3e; waves 01a2a1eb-8cdc-70bf-9361-2cbf5f793586; ponytail 01a2a1eb-957f-743a-8f45-3a2a5ef5c26a; lowbun 01a2a1eb-9edb-7781-a0fc-a9b7549ed70d; mohawk 01a2a1ec-342e-7498-b7f8-3e008539781a; sideshave 01a2a1ec-429c-72ed-b7cf-dcda2273d7d5; shag 01a2a1ec-4dac-7357-ac59-38e01934b489.

Human female faces and neck (ADR 0184, 2026-12-23): the face presets are mixed by `scripts/finished_kit/female_faces.py` from MakeHuman targets shipped with the MPFB add-on 2.0.18 (`data/targets`: cheek, chin, head, macrodetails, mouth, nose), CC0; no paid generation, no likeness of a real person. `scripts/finished_kit/neck_skin.py` evens the hard borders in the kit's own `Skin` and `Skin_Head` colour pictures, without new source material. Anthropic Claude Opus 5.6 assistance.

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/braid.py` (removed since, ADR 0188), 2026-12-22: 156 triangles of the generated bust's back, left under the braid of `Hair_Braid`, taken away, and 74 over its own vertices that close the underside. No new source.

`assets/animations/stances/meshy-human-female.glb`: three standing loops with a pair of daggers (away, drawn, ready) and the five moves between them, on the finished kit's own skeleton, no mesh. Original motion, posed as code with Anthropic Claude Opus 5.5 assistance in a live Blender 5.3 with the user, who judged and corrected it frame by frame; no motion capture, generated motion or paid service. New curves MIT; they start from Idle (Quaternius, CC0). See [the stances' README](animations/stances/README.md) and [ADR 0143](../docs/decisions/0143-the-accepted-stances-and-a-face-that-moves.md).

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/face.py`: new eyelids, eye white, shapes of the eyes, lids, mouth and brows, the painted brows taken off the skin and turned into tintable strokes. No new source: the paint is computed from the kit's own textures, the shapes are computed from its own mesh. Same assistance; MIT for the new parts, the kit's own terms for what they are made from.

### Casting clips (2026-12-17)

`assets/characters/kits/meshy-human-female/meshy-human-female.glb` was changed in place by `scripts/finished_kit/shoulders.py`, 2026-12-20: two helper joints, `shoulder_l` and `shoulder_r`, and the skin weights round the shoulders handed to them (ADR 0145). No new source.

`assets/animations/casting/meshy-human-male.glb` and `meshy-human-female.glb`: six original keyframed clips each (a charge and a release for Rift Bolt, Sundering Lance and Fold Shut) on the finished kits' own skeletons, no mesh. Authored as code with Anthropic Claude Opus 5.5 assistance (`scripts/blender/cast_clips.py`, `cast_clip_keys.py`, Blender 5.3 headless), at the user's request, after concept frames the user approved; no motion capture, generated motion or paid service. New curves MIT; the skeleton and the Idle pose they start from are Quaternius', CC0. See [the casting clips' README](animations/casting/README.md) and [ADR 0134](../docs/decisions/0134-spell-performances.md).
AI assistance does not establish exclusive rights. Human browser review is
pending despite numerical checks and Blender pose inspection.

## Undead kits made from the human kits (2026-12-19)

`assets/characters/kits/meshy-undead-male/` and `meshy-undead-female/` (`<id>.glb`, `kit.json`, `textures/`): the undead ancestry of [ADR 0142](../docs/decisions/0142-undead-ancestry.md), at the user's request, the Gravebound design the user chose from prototypes. Each is made from the finished human kit of the same body by `scripts/undead/make_undead.py` (Blender 5.3 headless, with `bake_ao.py` and `undeadlib.py`), written with Anthropic Claude Opus 5.5 assistance; the scripts are MIT.

- **Shape:** the human kit's mesh drawn in towards its bones and hollowed at the cheeks. Skeleton, rig, morph targets and UVs unchanged. Hair, brows and beards are the human's pieces, moved with the face.
- **Paint:** the skin, head, underclothes and iris textures are computed. A Cycles occlusion bake, mesh curvature and noise lay palette colours (docs/palette.json) over the human's own painted shading, and wounds, bones, teeth, stitches and ragged hems are drawn as shapes. No image generation, photographs or other sources. The complexions (`*-skin-*.jpg`) and eye glows (`*-eyes-*.png`) in `textures/` are the same painting in other palette colours.
- **License:** derived from the human kits, so their Meshy terms carry over as `LicenseRef-Meshy-Pro-private` (see above). The added paint and shape changes are original.

## Quaternius character customization kits (2026-11-14)

At the user's request for a customization screen with "all the options
available" in the packs, `scripts/character_kits.py` builds one kit GLB per
body from the CC0 base characters, rigged hairstyles/brows/beard, Ranger and
Peasant outfits (both bodies) and their alternate colour textures, plus UAL1
clips; see [ADR 0040](../docs/decisions/0040-character-customization-kits.md).
Git now tracks the 39 additional CC0 source files these read (listed in
`.gitignore`). Eye colours other than brown are recoloured offline from the CC0
brown eye by the repository's `arena-textures iris` tool (our derivative of a
CC0 texture; no new art source). Elf/orc kits and the elf/orc eyes are built
only from a locally installed QAL races pack, are never committed and are
labelled QAL in the GLB and manifest. Anthropic Claude Opus 5.5 (Claude Code)
wrote the adapter, runtime and UI; geometry, textures and animation remain
Quaternius's work under their original licences. Human rendered review is
pending.

## Quaternius library and default female (2026-11-14)

The user supplied Quaternius base characters, animation libraries 1/2, fantasy
outfits, props and races and requested curation plus an animated female default.
Base/animation/outfit/prop notices are CC0 1.0. Races are **QAL v1.0**, retained
locally for permitted game use but Git-ignored to avoid standalone source-asset
redistribution. They are not MIT or CC0. No attribution is required by either
license; preserve creator/license provenance.

See the [curated inventory](quaternius/README.md) for source URLs, exact license
scope, cleanup backup, SHA-256 hashes, runtime modifications and animation
limitations. The Python adapter combines the CC0 female full-body base and
selected UAL1 clips offline without modifying source geometry. OpenAI GPT-6.1
Sol assisted the integration code, tests and documentation; the mesh, textures
and animation sources are by Quaternius, not AI-generated. Only the selected
female and embedded textures ship. Human rendered review is pending.

Follow-up at the user's request adds the included CC0 `Female_Ranger` outfit
(without its hood), rigged `Hair_Buns` and source UAL1 `Jump_Start`/`Jump_Land`
clips. Runtime indices exclude covered base-body triangles; head/neck, eyes
and brows remain. Outfit and hair are merged onto the same verified skeleton,
not re-generated art. Source files remain unchanged. The same OpenAI coding
assistance produced these offline/runtime adapters and tests; authorship and
CC0 terms of Quaternius geometry/textures/animation are unchanged.

Entry-hitch follow-up: with the same OpenAI assistance, the offline adapter
now downsamples runtime color PNGs to at most 1024px and normal/data PNGs to
512px using the existing pinned Rust image library, preserving original
downloads. It prunes unused glTF records/binary views and shares duplicate
texture/image/sampler records. The prepared model drops from 57.7 MB to 9.2 MB.
This is optimization of the same CC0 assets, not new generated art or a license
change. No browser performance improvement is claimed without review.

## Default lighting

`assets/lighting.json` is the user's exported tuning preset from the former temporary lighting panel, included under the repository MIT terms. It is the default lighting the arena loads (`web/src/domain/lighting.ts`); with the panel removed (2026-11-25), edit this file to change lighting.

## BaseMale rigged character (2026-11-07)

`assets/BaseMale.glb`: original procedural Blender geometry, flat-color shader materials, 45-bone skeleton and eight authored keyframe clips, created via Blender MCP with OpenAI GPT-6.1 Sol assistance in Blender 5.3.0 Release Candidate. Prompt: “create a character model of a human male with animation rigging for left, right strafe, forwrad, back, jump, attack, cast” with a base outfit and armor later. No third-party model, reference imagery, texture, motion capture or paid generation service was used. The user copied the resulting GLB into this repository and requested local game integration; other subsequent human edits are not known. No source URL or third-party attribution applies. AI assistance does not establish exclusive rights. Binary asset publication/licensing remains unconfirmed; existing code licensing is unchanged.

`scripts/prepare_character.py` creates `web/public/assets/characters/base-male.glb` without overwriting the source. It isolates the character scene, removes authoring extras/local paths, orders all eight clips explicitly and excludes Jump's root translation to avoid double-applying simulation height. Binary mesh, joint/skin and remaining animation data are retained. The player uses the imported rig when ready and the procedural fallback otherwise. Idle and locomotion loop; Jump follows rule-owned flight; successful Pulse uses a cosmetic Cast release. Attack is retained for future presentation, not exposed as a new ability. The outfit is modular, but there is no complete hidden unclothed body, IK control rig, facial rig or armor/customization UI. No game-rule or runtime AI dependency was added. Human rendered/browser review is pending; see [ADR 0021](../docs/decisions/0021-base-male-skeletal-character.md).

## BaseFemale rigged character (2026-11-14)

`assets/BaseFemale.glb`: original procedural Blender geometry, matte vertex-colour shader materials, 45-bone skeleton and eight authored keyframe clips, created via Blender MCP with Anthropic Claude Opus 5.5 (Claude Code) assistance in Blender 5.3.0 Release Candidate. Prompt: the user's written specification for "an original stylized high-fantasy human female character for a third-person arena game" following [the art direction](../docs/ART-DIRECTION.md): about 7.5 heads tall, chunky sculpted high-ponytail hair with swept bangs, base tunic/leggings/boots/bracers as separate meshes, a rig mirroring the BaseMale hierarchy, and clips `Idle`, `Move_Forward`, `Move_Backward`, `Strafe_Left`, `Strafe_Right`, `Jump`, `Attack` and `Cast`. Body, head, hands and hair were built from code-generated sweeps and ellipsoids, voxel-remeshed and decimated; colours are painted per vertex. No third-party model, reference imagery, texture, motion capture or generation service was used, and no existing game's characters, armour or insignia were referenced. No source URL or third-party attribution applies. AI assistance does not establish exclusive rights. Binary asset publication/licensing remains unconfirmed; existing code licensing is unchanged.

Skeleton: `BaseFemale_Rig` with one non-deforming `root` at the floor and 44 deform bones (`pelvis`, `spine_01`–`spine_03`, `neck`, `head`, and per side `clavicle`, `upper_arm`, `forearm`, `hand`, `thumb_01`–`03`, `index`/`middle`/`ring`/`pinky` `_01`–`_02`, `thigh`, `shin`, `foot`, `toe`). The `assets/BaseMale.glb` source was not available locally, so these names follow the documented BaseMale bone set and count rather than a verified name-for-name copy. Body weights are Blender automatic weights with smoothing at shoulders, elbows, hips and knees; garments copy the body weights; face details and hair are rigid to `head`. Body faces fully hidden by the outfit were removed (no complete unclothed body, as with BaseMale). Locomotion clips keep `root` in place; `Jump` carries 0.45 m of root translation for the game to strip. `Idle` is a 2 s loop; the locomotion loops are 1 s, `Jump` 1.1 s, `Attack` 0.9 s and `Cast` 1.2 s. Source SHA-256: `ad7d4bf7f08a4c66ebcc1afacf77d2f13cb5e708871ebf0bfc6fac379f675d7b`. `scripts/blender/base_female/build.py` regenerates the file from code (Blender 5.3: `blender --background --factory-startup --python scripts/blender/base_female/build.py -- --clean`); on 2026-11-14 both a headless run and a run in the authoring session reproduced the hash above byte for byte. The builder scripts were written with the same Claude assistance and are covered by the repository MIT license. Game integration (2026-11-14, same Claude assistance): the player now prefers this model over BaseMale. `scripts/prepare_character.py` writes `web/public/assets/characters/base-female.glb` without overwriting the source, applying the same scene isolation, canonical clip order, extras removal and Jump root-translation stripping as for BaseMale. The client scales it to the shared 1.9 m height and uses its own Jump/Cast timing. At the user's request the same day, rigged players are disabled by default: the build ignores this source unless `ARENA_RIGGED_CHARACTER=1` is set, and the game uses the procedural character. Human rendered/browser review is pending; see [ADR 0029](../docs/decisions/0029-base-female-player-character.md).

## Infusion icons (2026-12-21)

`assets/icons/infusions/{glow-whetstone-gleam,glow-ember-temper,glow-adders-weep,glow-ashen-shroud,glow-rime-whisper,glow-scrivened-steel,glow-hoarfrost-creep,glow-cinder-fissure,glow-crimson-oath,glow-thunder-vein,glow-geodeheart,glow-wandering-moons,glow-pale-procession,glow-hollow-star,glow-starless-maw,glow-vigil-dawn}-{128,256}.webp`: the icons of all 16 infusions (weapon glows, ADR 0150), the four first and the twelve added on 2026-12-21, one per `weapon_glow` item of `crates/arena-world/src/economy/catalogue.json`, which names each as `infusions/<id>`. All 16 were made with Meshy's image-to-image (`meshy_image_to_image`, model `nano-banana-2`, 6 credits each, 96 credits in all, one generation each, none retried) by Claude (Opus 5.5) on 2026-12-21, while the user was away, from one prompt per icon written for the set: the same sword in every icon (a straight double-edged blade running diagonally from a plain dark iron crossguard and grip in the lower left corner to its point near the upper right), its infusion's light and motion on it, a dark ground in its hue.

- **Every prompt** was the spell icons' brief (docs/ART-PRODUCTION.md) word for word, with "no hands" added to its exclusions, the subject "a single straight double-edged sword blade, shown whole and not cropped, running diagonally from a plain dark iron crossguard and short dark grip in the lower left corner up to its point near the upper right corner, the blade {effect}", then "Spell light: {light}. Background: {ground}, filling the whole square edge to edge, darkest toward the corners, soft mottled brush texture, no shapes or objects in it. Match only the painting style, brushwork, lighting and full-bleed framing of the reference icons; paint the new subject above, not theirs.", sent with the same three style references as the class icons (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with (effect; light; ground) and Meshy task id:
  - `glow-whetstone-gleam` (`01a29830-118a-72e4-8479-a8a32aca10e5`): bare polished cold steel with a single bright pale silver-white band of sheen sweeping along it and one small sharp white glint on its edge, otherwise plain unlit steel; pale silver-white and cold steel blue, faint; a deep slate blue-grey wash.
  - `glow-ember-temper` (`01a29830-2318-7687-9006-a5d8ab63f0ea`): fresh from the forge, its cutting edges glowing orange-hot, warm molten gold light running up the flat in streaks, a few bright sparks lifting off it; forge orange and molten gold with a near-white core along the edges; a deep dark ember red wash.
  - `glow-adders-weep` (`01a29830-350c-7700-9aa7-a5e1dd72c57d`): coated in glowing wet green poison, dark green ooze sliding over the steel, bright green beads along the edge and luminous green drops dripping from the blade and its point, a thin green fume; sickly bright leaf green with a pale green-white core, never yellow; a deep dark green wash.
  - `glow-ashen-shroud` (`01a29830-4706-75b8-80e6-0320ce7de567`): blackened and wrapped in thick slow charcoal smoke rolling up off it, a few tiny orange embers winking along its edge, flakes of ash drifting; only tiny points of ember orange inside the dark smoke; a dark smoky charcoal blue-grey wash.
  - `glow-rime-whisper` (`01a29830-576c-7384-9363-d10385d233cf`): glowing pale ice blue all over with a white-hot cutting edge, a soft white frost mist trailing off it; ice blue and white; a deep midnight blue wash.
  - `glow-scrivened-steel` (`01a29830-74ef-722d-9c66-2e221a7312ff`): dark steel with glowing gold abstract angular carved strokes climbing up the middle of the blade, simple marks that are not letters and not runes, small gold motes rising from it; warm gold with a pale gold-white core; a deep night blue-black wash with a faint warm gold glow behind the blade.
  - `glow-hoarfrost-creep` (`01a29830-8685-731c-a0d0-621a1d45c5c8`): crusted with feathery white rime frost crystals growing up from the crossguard over its lower half, its upper half glowing cold blue, a cold white mist spilling down off it; white and pale cold blue; a deep cold blue wash.
  - `glow-cinder-fissure` (`01a29830-981e-7293-9e36-e5b5ab0ef6be`): covered in a black charred crust cracked into plates, bright molten orange-gold light glowing in the cracks like lava, small cinders lifting off it; molten orange and gold, near-white in the widest cracks; a deep dark red-black wash.
  - `glow-crimson-oath` (`01a29830-a99a-7777-b3f4-42d43aeedaab`): burning hot crimson leaning to magenta all over with a white-hot cutting edge, a torn trail of black smoke dragging behind it, crimson embers; hot crimson and magenta with a white core; a deep dark crimson wash.
  - `glow-thunder-vein` (`01a2982f-1dd5-7392-bf84-72bdda6d0194`): dark steel with crackling blue-white lightning arcs crawling along it and jumping between its edges, one jagged arc leaping down from its point, small sparks spitting off; electric pale blue and violet-tinted white; a deep stormy indigo wash.
  - `glow-geodeheart` (`01a29830-baab-75f2-b1c5-fc344db06bbe`): with rough amethyst crystals grown out of both cutting edges like a split geode, the blade between them faceted violet crystal glowing from within, small sharp glints; amethyst violet with pale lavender-white glints; a deep dark violet wash.
  - `glow-wandering-moons` (`01a29830-daa9-72ae-bb5c-53e1ae90cb24`): softly lit, with three small pale glowing orbs like tiny moons circling it at different heights, each orb leaving a short curved streak of light behind it; pale silver-lavender moonlight; a deep night blue wash.
  - `glow-pale-procession` (`01a29830-ebbd-7371-85ee-957a7d34985c`): wreathed in a ghostly see-through teal-white flame flowing up the steel, pale ghost wisps curling and rising off it; pale ghostly teal and white; a deep dark teal wash.
  - `glow-hollow-star` (`01a29830-fd84-71b5-872f-d65761ebacfd`): glowing deep violet round a star-white cutting edge, a long trail of night-black smoke with violet light inside it, small motes of starlight drawn in toward the blade; deep violet with a star-white edge; a deep dark violet-black wash.
  - `glow-starless-maw` (`01a29831-0f17-7267-946a-31bed8eca7d9`): a pure black void that swallows the light, outlined by a bright torn violet-white rim, black smoke pooling round it and small specks of light being pulled into it; only the thin violet-white rim and the specks of light; a deep violet wash.
  - `glow-vigil-dawn` (`01a29831-2044-7214-8ee1-10d1d71b13a7`): radiant with warm white-gold holy light, soft straight rays of light standing out from the blade like a sunrise behind it, a band of brighter light climbing it, small gold motes rising; warm white and soft pale gold; a deep dusky blue wash with a warm glow behind the blade.
- **`glow-levin-edge`** (added 2026-12-26, the seventeenth; Claude Opus 5.6): the same model, three references and 6 credits, task `01a2b5b6-c48c-75b8-8e56-6a25dcb70e95`, from the same brief with the blade "completely sheathed in light green plasma that hugs its outline, a white-hot line of energy down its middle, short jagged light green lightning arcs" on a deep green-black wash. Master `glow-levin-edge.png` SHA-256 `6d94de2890cd75666074f738eb96803d20ea7dac3d91ebb52f3f657456baf9c7`.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/infusions/`, all 1024² PNG:
  `glow-whetstone-gleam.png` `7304834dcc3a46d0cef18c4bc5a8cc9c29e2468f8c7d1130ad817fcf81bbd4ff`,
  `glow-ember-temper.png` `30a2d7cd493118de2dde47c79277c0672e660cc08f2e02e4a43c2e163bd1fd01`,
  `glow-adders-weep.png` `b2ab28711280c26f06c3095dac05cb1b1da79e210677bf2b1b7af73c35211491`,
  `glow-ashen-shroud.png` `68f3cbbc465d3a5060b0d7ccae6c6cdd65019f4782baeac2867d596030d4fd25`,
  `glow-rime-whisper.png` `a842e5a252374a517fb20f8671f0eb0c750feb64a5057c7017f77653974fb1f5`,
  `glow-scrivened-steel.png` `b1c7291730822b4a2577dd4cab2c6ee06080cce97193194a28ed0da97f0b686b`,
  `glow-hoarfrost-creep.png` `965a447f8061fecc407fb532110997b77330fbd06ef20a189ace27f8193eb63e`,
  `glow-cinder-fissure.png` `831538d6b40e759bebf8be2048eb51395bc4167c7d951d81644acb34e8ac8520`,
  `glow-crimson-oath.png` `d67bff5e903d8cef37679a2e258451571030b97f0bf1dd6112d848acd81c9d83`,
  `glow-thunder-vein.png` `f9ba72cd0b604f15a649b1558f5047c8e06d6cde8c3926384b91f9db991d9835`,
  `glow-geodeheart.png` `50b3fa78a359140d9e45695192f48d657985043864f7ef4a02fc857b0707c416`,
  `glow-wandering-moons.png` `0f10cd5fd9d1820f54ef9de1249c95ee6bfda8493f5416a3075f65f432cd3dd7`,
  `glow-pale-procession.png` `b09c7161ae8142047db4af87dd32d3ed1caf1c906738eb6cc6f9038d8201bb19`,
  `glow-hollow-star.png` `e93e109820152c88fba2ab0942ffdda541297ef8f2c4aad8310df3c9edd9c15c`,
  `glow-starless-maw.png` `4284634febe7a77d83bfb02718dc41c3da36ad86462fe4e9b08204121cf092d1`,
  `glow-vigil-dawn.png` `e7fd81e4565ebc7b073cc087b4cc6e91e3bec9c66df8c1fde04ad11e2c063e1e`.
- **Prepared** by `scripts/prepare_infusion_icons.py`, which uses `scripts/prepare_icons.py`'s downscale (whole square, linear light, blacks lifted to night-1), except Rime Whisper's, whose master came with a thin pale border: its centred 930 px square is used.
- **Notes from the review:** every icon paints its own infusion on the one sword; none has text, a face, a hand or brown. At 40 px they read by colour and silhouette (the venom's drips, the smoke, the crystals, the moons, the black void blade). Scrivened Steel's gold marks are a zigzag of strokes, near to a pattern of runes though not letters. `nano-banana` models are Google's Gemini image models, so the output probably carries Google's invisible SynthID watermark (not checked). AI assistance does not establish exclusive rights.

## Infusion matter: blood, lightning, ice (2026-12-25)

`assets/textures/infusions/*-data.png`, linear data that `weapon_glow.wesl` colours and lights ([ADR 0200](../docs/decisions/0200-each-infusion-its-own-shape.md)). Original, made by the scripts below, written with Claude Opus 5.6 (Claude Code) at the user's request; fixed seeds; no outside picture, model, texture or generation service, no credits. The user approved the blood and the lightning from sheets on 2026-12-25; the ice awaits their review. Repository MIT license, no attribution needed. Meant for spells too: the two throws of blood in `drops-data.png` are drawn by nothing yet. Since the paintings of 2026-12-26 (above) no infusion draws any of the five; they still load with the game.

| File | What | Made by (`scripts/vfx/`) | SHA-256 |
| --- | --- | --- | --- |
| `blood-data.png` (512x2048) | blood that covers a blade, 16 frames | `make_skins.py blood`: a liquid simulation in PyTorch | `b28d734f3023003a64115b94113ab535c2fc4c0357ec2bd18302918bd8c2dc36` |
| `storm-data.png` (512x2048) | arcs that crawl on a blade, 16 frames | `make_skins.py storm`: dielectric breakdown | `889c2a0855d6824e6f4134fd4efac931cd4b96c763e1b0394f5ffe764387bbbc` |
| `ice-data.png` (2048x512) | ice grown on a blade, its shards lit from inside | `render_ice.py`: Blender 5.3, Cycles | `87a6eca50ae56625b963b60f403fd3ea13923f401d4fa150a988f2597a53fa64` |
| `bolts-data.png` (1024x1024) | eight great bolts | `make_bolts.py`: dielectric breakdown | `9337769adba56fce7184ff4a65113ff473508a927281ff638233809b8edc6a7b` |
| `drops-data.png` (1024x1024) | two throws of blood in eight frames, six ropes that sag and snap | `sim_blood.py`: Blender 5.3's liquid (Mantaflow); `blood_strands.py`: the equations of a liquid thread | `0bd90f9057835d7d9e00ae2b5a14947e68f3392a30783d4d268504d2c9ffa8cf` |

`pack_infusions.py` packs them from the git-ignored `target/vfx-cache`; `--check` compares.

## Removed test weapons (2026-12-24)

`assets/Aetherthorn.glb` (a crystal staff) and `assets/Verdant Eclipse.glb` (a glaive), the user's own Blender models of 2026-11-07, made with OpenAI GPT-6.1 Sol assistance and published under the repository's MIT terms, were test weapons worn on the back. They left the game and the repository at the user's request ([ADR 0192](../docs/decisions/0192-one-home-for-each-thing.md)); the Git history keeps the files and their full provenance.

## Arena textures (2026-11-14)

`assets/textures/stone-floor.png` and `stone-bricks.png` are prepared from CC0 3DTextures.me stylized sets; sources, hashes, license and modifications are recorded in [assets/textures/README.md](textures/README.md). The character textures generated in `crates/arena-client/src/textures.rs` are original code (Anthropic Claude Opus 5.5 assistance, Claude Code, 2026-11-14) under the repository MIT license. See [ADR 0030](../docs/decisions/0030-stylized-surface-textures.md).

The public repository includes original procedural visuals and support for an optional third-party stock character. The browser spike generates its meshes and flat-color materials in crates/arena-client/src/lib.rs; the HUD lightning mark is an original inline SVG path in web/index.html. These code-authored prototype visuals are covered by the repository MIT license. No external reference imagery or asset generation service was used to create those procedural visuals. Use original characters, silhouettes, iconography, sounds, and worldbuilding.

For every added asset record its path, creator/source URL, license, modifications, and attribution requirements. For AI-generated assets also record tool/model, date, prompt/reference provenance, and human edits when available. Do not claim exclusive rights from generation alone. Check provider terms before publishing generated assets. Never use protected game assets as source material.

Code and docs default to MIT; asset licensing must be explicit per contribution. Prefer CC0 or CC-BY-4.0 for external assets and keep notices alongside them. Decide a uniform license for original production assets before the art milestone.

## Crossed back blades (2026-11-07)

`crates/arena-client/src/weapons.rs`: original code-generated weapon geometry and materials, created with OpenAI GPT-6.1 Sol coding assistance. The first iteration was a pair of dark-metal, purple-edged swept swords; the user gave positive visual feedback. The current iteration is a pair of center-gripped, double-ended storm glaives, with opposing hooked blades, green emissive edges, additive halo ribbons, cached animated electrical arcs, and green light spill.

Prompt/reference provenance: the user requested an X on the player's back, then supplied two game screenshots to communicate center grips, blades at both ends, a crossed mounting arrangement and electric green glow. The subsequent refinement narrows and sharpens the blades and places both glaives flush in one intersecting back plane, per user feedback. Only those broad features informed the new original procedural silhouette; no screenshot pixels, textures, meshes, ornaments, insignia or other game asset data are included. No asset-generation service was used. Geometry, materials and effects are authored in Rust. Licensed under the repository MIT license; no additional attribution requirements for this original code. Human rendered review of the thinner, flush-mounted refinement is pending.

Latest glaive refinement (2026-11-07), at the user's request: widen the broad blade faces without thickening the edge-on profile or widening the green cutting-edge bands. The authored maximum face width increases from 0.21 m to 0.35 m; the thin depth, length, sharp tips and intersecting back mounts are preserved. Halo and electrical paths follow the new outline. Same original Rust geometry, coding-assistance provenance and MIT terms as above; no new external references or assets. Human rendered review is pending.

Crescent/angular follow-up (2026-11-07): the user requested a crescent cutout and additional sharp edges/turns rather than one continuous curve. Original authored profile corners now form an open inner recess and three angular outer teeth per blade end. Mesh faces and decorative traces follow the concave outline. Same coding assistance and MIT terms as above; no additional external imagery, geometry or generation service. Human rendered review is pending.

## Procedural humanoids (2026-11-07)

`crates/arena-client/src/humanoid.rs` and the rounded mesh cache in `graphics.rs`: original code-authored humanoid geometry, facial features, hairstyles and flat-color appearance presets, created with OpenAI GPT-6.1 Sol coding assistance. Prompt provenance: the user requested more human-like models with arms, legs, face, hair and eyes, leaving room for later configuration. No external reference imagery, downloaded character data, or asset-generation service was used for these humanoids. Repository MIT license; no additional attribution requirements. Human rendered review is pending.

Follow-up procedural movement animation in `crates/arena-client/src/animation.rs` and the humanoid joint hierarchy was authored with the same coding assistance at the user's request for walking, idle and jump motion. Original mathematical poses only; no external motion capture, animation clips, imagery or asset-generation service. Repository MIT license; human rendered review remains pending.

Rounded-model follow-up (2026-11-08): the user supplied a screenshot of this prototype and requested less boxy geometry, smooth joints/arms/legs/shoulders/hands, more expressive animation and no leg crossing during strafing. With OpenAI GPT-6.1 Sol coding assistance, the Rust builder now uses overlapping ellipsoids and thumbs, softer material finishes, chest/head articulation and an outward-only strafe gait. No external character data, motion capture, new binary assets or generation service; repository MIT terms are unchanged. Human rendered review of this refinement is pending.

### Interface fonts

Bundled from the pinned `@fontsource` packages in `package.json`, all SIL Open Font License 1.1, unchanged: Alegreya, Alegreya Sans, Marcellus, Cinzel, Spectral, Metamorphous, Inter and JetBrains Mono. Each package's `LICENSE` with its copyright line ships in the site as `assets/licenses/font-<name>-OFL.txt` (`scripts/font-licences.mjs`).

### Ported effect code

The stroke profile and the tearing thresholds of the torn ribbon paint (`crates/arena-client/src/spell_vfx/fx/torn.rs` and `torn` in `fx.wesl`) are ported from [slashfx](https://github.com/KanghyuckMoon/slashfx), **MIT**, Copyright (c) 2026 KanghyuckMoon, 2026-12-25, with Anthropic Claude Opus 5.6 assistance. Its notice is `slashfx-LICENSE.txt` beside the code and ships in the site as `assets/licenses/slashfx-MIT.txt`. No picture or other file of slashfx is used.
