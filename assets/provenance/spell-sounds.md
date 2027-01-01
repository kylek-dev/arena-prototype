# Asset provenance: spell sounds

## Spell sounds (2026-12-17, not in this repository)

The sounds that `assets/data/sounds.toml` names
([ADR 0135](../../docs/decisions/0135-game-audio.md)). **They are stored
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
  The Gladiator's 13 sounds for its 12 abilities with a new look, and the
  three of its greatsword's hit, were generated on 2026-12-28 from the original
  prompts in `scripts/audio/plans/gladiator.toml` (541 credits, the user's cap
  being 4,000). They were chosen from measurements, five of them against the
  tool's first choice; nobody had heard them when they were entered.
  The user approved them the same day ("good"). The sounds of its other seven
  abilities, one each, followed from the same plan (324 more credits, 865 in
  all), five of them again against the tool's first choice, and the user
  approved them that day too. The sound every parry shares
  (`parries/hit-1` to `-3`) is not generated: layered on 2026-12-28 from
  four recordings of the Sonniss bundle named below (a metal swing's hit, a
  sword sliding off, a file on iron, a metal thud). **No person has heard it
  yet.**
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
  The Sunwarden's 31 sounds (28 for its 22 abilities, 3 for the hammer) were
  generated on 2026-12-28 from the original prompts in
  `scripts/audio/plans/sunwarden.toml` (1,212 credits, the user's cap being
  4,000) and chosen by measurement, Anvil Blow's by the agent. Under the
  hammer's hits (`sunwarden-swing`, Anvil Blow, Crucible Blow, Sundown,
  Anvilfall) lies a recorded thud of the same Sonniss bundle. The user heard and
  approved them all that day.
  The Tidesinger's 27 sounds, for its 22 abilities, were generated on
  2026-12-30 from the original prompts in
  `scripts/audio/plans/tidesinger.toml` (1,367 credits of a budget of 1,500)
  and chosen by measurement; Saltmouth's was asked for three times. The
  user accepted them on 2026-12-31.
  The Necromancer's 25 sounds for its 21 abilities were generated on 2026-12-30
  from the original prompts in `scripts/audio/plans/necromancer.toml` (963
  credits, the user's cap being 2,500) and chosen by measurement alone.
  Soulwither's prompts were rewritten once. The user refused them all.
  On 2026-12-31 they were replaced by 39 sounds in layers (`*-layers*`),
  mixed by the scripts of the `pvp-spell-sfx` skill as
  `scripts/audio/compositions/necromancer/` says: single layers generated from
  original prompts with ElevenLabs (2,035 credits; 2,998 for the class, the
  user's cap being 4,000) and recordings of the licensed Sonniss GDC 2026
  bundle, which never went to a generator. The user approved Requiem Spike,
  Clutching Dead and Sealed Phylactery first, and the other 18 abilities' later
  the same day. In the table a composed sound has the digests of
  its layers.
  On 2027-01-01 the redesigned class (now the Soultaker) got 19 sounds of its
  own in the same way, for Soul Spike, Coldstare and Boneplate, Wall of Flesh,
  Ossuary, Knell and Marrow Shard, in place of borrowed ones: 29 takes of 12
  new layers from original prompts (386 credits; 3,384 for the class, the cap
  still 4,000), older layers of the class, and recordings of the same Sonniss
  bundle, none of which went to a generator. Every take was chosen by
  measurement alone, by an agent; nobody has heard them yet.
  Later that day Knell's toll and Marrow Shard's hits were mixed again for
  their new looks and the burst was added (2 more sounds), all from takes
  that were there already.
- **Made ready** by `scripts/audio/prepare_sounds.py` as
  `scripts/audio/recipes.toml` says (trimmed, scaled to a peak of 1, encoded
  as Ogg Vorbis at 44.1 kHz with python-soundfile 0.14.0).

| Sound | Take (MP3), SHA-256 | Game-ready (Ogg), SHA-256 |
| --- | --- | --- |
| `anvil-blow/hit-iron` | `cb766d3caf7948e665f5c63b5c2e8926ebbfb8ca63be4dbf7ae70ae6cb6ff39e + fbddd205ce005fef5f61e1035a439b8d0d1655e7b8e202bb98487c9606f6ed18` | `d768f754d63e33d61bccf118ebee04ff2b6dd11f5152289a60417aa3e1542c4b` |
| `anvilfall/aura-end-2` | `27f80d68dd963e69cf1ff023ded82fd962b8a1213c8185538b167f81cd5d542a` | `57559d63df4ebee14f777466ea3a19f5d793c6545d4e537f8c88bc8c38bb2361` |
| `anvilfall/hit-iron` | `bacffa00bb1c45345e5ce160ac99be514728d921f841c9140be54466109aa0b1 + f8c68de625743f17c3b714dcd2782e1c58581d530894a76098427405eb3be511` | `9f778a76a0650185011973cd5c3abb2398c8425de97da12705e997a38b93dc0b` |
| `ashen-flight/release-layers` | `3145c9e0d6a7c9780869819bab5357289178cae684b75a14d6ad214220dd73fc + e970618de01fd1365d4bd02e5765f52fcbd37b43c6b766f16a701196447dc3cb + fa4b5726e9bae826641baff02900c60b4a260ec617b78b6bb078dd104c34841f + cd2774ed4fad61f3a6583794dc8ce27c4d981440b1bac87c69e6b791fbd0b0d4` | `6a8ece85c5d5c4d82697d10158702224c2c2a95c3a545e8d43fd4e2855e92f6e` |
| `ashfall-breach/hit-5` | `78c5bd262f8b8e090bbf22f9b5d9a643803fdba90ce94e801ec2f693f6dac2ab` | `387a9057940b1a8de76e8fb74cd5f446836785b412fd86be995b3805eb01075f` |
| `ashfall-breach/open-5` | `e5617a982b3697b0d18e0be58a9f4f0e8557ebbdf92de014a9cb5b5df46d08ac` | `b4a3056ccbaf099eb81234f9807a3443d37ef7544ae82c493dbd7cd78494949b` |
| `become-the-dark/aura-end-tar` | `794a3e3084f4efa4a0611c7392b4c3766af567c3b193dc40e93a185dbfaadfd2` | `e3e0500386db384f21cf36999019084cf942e48f87966079f4f67af34cac84fb` |
| `become-the-dark/release-tar` | `4618dc2b8cfeaa316f25daad75a7c0f78b0be8bdc443caf71b41f4de795ee8f5` | `8b50c3d4f0988a3b4d87cad2c6624daebeb7511bcc1462971fde71554ff04120` |
| `bent-haven/end-3` | `6bf389b6e342b36be309ae8098b96c02706291456047fcefebaefc47c4b0e00a` | `6075584142c7caca03aea216b46821e5352cf0ce1a95da43832936b58f3ae4c2` |
| `bent-haven/open-3` | `9a117d9dceb2b7e6905d9ec5e559387ff6be517433806f8befb9c54595e0de3b` | `8bb204d6dab881d6a5c8c1a2e16f9eb5b4c2b660dcaa4b096d84ae09868ee4a3` |
| `breakwater-veil/release-1` | `be8712e8280761aaa6b44f88d7f361efacf49104ec64b330459f77e607740ba8` | `8e2190a906dcc125dc7967da820c7540c05e3938c83cc8a467e3f1b48cf87603` |
| `brimming/start-3` | `f953ca10ed925dade0b7d5c3e8e2ec3d44839dc6aeabb6ad90f6797b2cd2cab8` | `0d40a4308302a3a1c8d5f82a6f79d1d8904a4d58781bcb841446b6320994c60c` |
| `brimwater/release-1` | `5d162a8f31d3be67a3fd7dbaa4e578d73c840736905e951d421207b6e6f89eca` | `e5a64c42762578437b37886145f2fdbaeeed0951194ea7d9906375a36aa0c158` |
| `broadside/release-3` | `559ebfdd9c567840e1ad797a464a912b2968aa0c91ca6b0e54eec5ae4b4a8fee` | `12fb0172fc209b69982c087ee6b2047b98adb4786523c671bb0ce98222b597aa` |
| `burn-clean/hit-2` | `7cfb8db9eaabc4c9ce409a5dbad2c1390c91b072f8914a98b7480bd4c8db8788` | `882ce550186423b6c1bb1ff170e5c4086775ef73b7c6b01143565520874ad4e1` |
| `carrion-bloom/ground-end-layers` | `dfd544da321e561f350d2e881a671a757c968b58780bf0f4545bfd1577486a5d + 25211fc3d578e05ba925e2d98bcbc0012f217cd0375effd51aad52853c5a620a + 86c6017b0e06216945af39617ed9b807c91e8d330a5ec41f1aa94fe5e0721273 + 8ee59abd686a6e5281f27e8c604dd22912f0d4a347da90c1308132bddb2d39c7 + c9017ae39f57aef41ade1d3871fecd32a3c117f9754069cec5a0da663db53f2f` | `3128e26bed351ce32e60775804890aa5d809caaf30762e97f284354b9ee4168a` |
| `carrion-bloom/release-layers` | `0960a147fc0278df14e35bac4f6338054ef21e83bbb911b62442a5017a7dfcf5 + e3edfd5281ffc6e07606a1efafb883b0397a7b77ab912b64c136d811846cd91c` | `db6656ebc384da06cfe32fe896a1030cdd2b71f13ee5b6bdf00ab5b901867274` |
| `chain-haul/aura-end-3` | `e82c5f6a732833907d0da811f8e0fe4cda48e6fe4c105fb4d8d86205db2ae78a` | `7ec0402dc40e842926e7ccd3d3c2f72d1f911cb65348b212580ef6ec9bd2f46a` |
| `chain-haul/release-3` | `a6dd012132622be95c6017c00a691efb1f86c00d63033a88269f3176fe5be3f7` | `5fdfc13c8526154607e9cca3b6d5188581f1cc4853e4297fc89ea9724761ad53` |
| `chainbite/release-2` | `b3e746006c34f0e3036f10a6a7f13faae3e761036246e979ed47a58d805b6313` | `8efb168c1e0c0b25205c3d3d01b98bcb53098fd1cf5c6923b96bdee9c283dc0f` |
| `chainsweep/hit-3` | `553355b71ec855448c1ce0260a2fb10e9008f6d21d848096acca6bf82e367133` | `5fe5e09a8800015c213d0b3b84f365e7b9899bbdd03f1400d2e31bd70899e3ac` |
| `chainsweep/release-3` | `75d6a695599eddca70940041b1970fafbf3f3382f3b97086220c1a7023efdbf2` | `1df0122ade75145bbfd25ca835d446e3e63013a71d2ebce71140956492fd64ca` |
| `chainvault/release-1` | `8164ced7a8d9441cfcb7941b7893d2e69193edb7752ad8dd305c6ac5f4e58b0b` | `20d93f52ecec80068f37114b21bfe4a67fc10edd43f8855e009312bcb797f1cf` |
| `champions-challenge/hit-1` | `7243efa40eab2290fd7d7ee687801e95b32fa705292bbc394e73eaf41bff2c08` | `66585ebcf01f3a162140bd68827d92e087cf2a31561879181cb46b5ec14299e4` |
| `champions-guard/release-2` | `14aeef289f8c31cdd388fc6e70d46856abab47fabd0d5fc32a113e5783a2b2e6` | `318254a1ddbf1a9691347d828e1cba3e34e10531598dabbc789fda848569da43` |
| `choir-of-the-unburied/release-layers` | `a6e570d5a3f6bcc0cbfd5acd804cc75ea335bcae91fb27778c763422c73ddbd1 + 0db66d4c5f1e57c38f2c11be8155ab5501f6222737ed7d61a3ba91a10b232261 + 51368d69c3c32d3adc88bad5bfa8d96f9d663df567b60f572c91cedebdaf42f2 + fc9a28ea6fbd375f09f8a02f6a34a7193110b90698dab93c6a92daa5fcc9a40c + 58d5f9ae32c248b49b1f052ee52816ca748f26a426411d7c5ab94942c347dd5d` | `766d4194ae3c733802091546b2d9999580e0395da93a36fc3655f60a34949db2` |
| `clearing-refrain/release-1` | `53851b2c5ea5cf8713ab491a85db3e70368fc0d9aa3c8d1fd8f694d202a5e3e6` | `014fba8ccf6ddfea604ae90b09ff0ff9844efe53cb097408213f420571055516` |
| `clearwater-rinse/hit-3` | `95b4042cbc20eb0a7c6eb4699c5b0e05f323f0ac83b1f9d879effc1aab2a8042` | `3738ca91f3cdef7b309ac0665f7a3ecef83ac75bed3dd371a1f1fd54557d0df8` |
| `clutching-dead/aura-end-layers` | `0230b6f56db1bdbc3790a9933a73f93ab5b0db09b936cc754d6fe3e5bf62bcd3 + c9f235f8ae7dd4b8021e8d354d6adf020f6370b28802478746e36b523d47a31e + 25211fc3d578e05ba925e2d98bcbc0012f217cd0375effd51aad52853c5a620a + a7614a553f1ecddcd84b7f99cb2bd6c4051af0eaa6fdefcf1ed30efe05d94e8d` | `9e5ff4cb2330583c15db21b5f03c80e8ce1e8fcb2971ca21a7e6eb6bcbba51a7` |
| `clutching-dead/hit-layers` | `c9a90de10e694b288b1d9c7997fb0789302eb5fa5441d18b25fbc882111f25bd + 25211fc3d578e05ba925e2d98bcbc0012f217cd0375effd51aad52853c5a620a + 11eb1e8d28a690baae4a280b8201332121cc4ae518e4e7aba21345eb6c7f9d54 + 2f9188b29bf8089a6e7afb782f4280983451ba1ea7b7ca23f85dca1d169814d6 + bce38d00edf123a45f044e5ecf0cb41b10100213c6ab5c35b4213aa7826a3ea9` | `55ad8cba66e3de622dbb4316d6e22a92f25de3d8a20890b1f03b636e43d86623` |
| `coldstare/aura-start-layers` | `bc941a52c8307f8deea689551855da570d14a9ccd8e3224da6148c1e77911dc8 + 0062d439010b1acbcd138d95b308ab0f263326c32bef2c1ed53d2d2ed403caef + 9d9c2ae33e047d4df1b505f3e24a6e889ea50bbc63238f1d5d3bcab806ef4c99 + 54b5a74f954219ab5df0b12b70623fb606a118f12be8c217e1b7122d5150c3b0` | `74c891d906cd4892fd5b3bcac3974d98570027e050233a9f09611c38bb6908f7` |
| `coldstare/stance-off-layers` | `b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + ca7ab4c23db40fcf188329c09419f8a9336263729b6312dbde8e9623f3501bcc + 7ca6b6444ef4c1b9ddcd99c7fdce1a6856d1b97e55f947b562e9b0c950e3e9fe + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410` | `b0d209da96fc4c0d03d728c78a212cac385a96eb1af8b034b70bd063ba8e2542` |
| `crescent-toss/hit-thunk` | `eb3bf92506dbc131f1e270c57b243c3ece643e678f62676b5a484cf55e1c61d0` | `822492407071eb215c7cc0f902763977af5c08e997e5fd5a014be40e160627bd` |
| `crescent-toss/release-whip` | `285f93b56e18c1b308d711ba1a29b51d59de6c2ec27518537d59a6b13cfc1fcd` | `eabcb4fe8450077c34ed914d0272d8cd282490958ce63d0255e48885b524c6cf` |
| `crossed-blades/release-steel` | `cfe7d7f240eb6180354406e70c156e5df74f3bb2cf175cee5537ca7ba1a7deb6` | `d723dad8cbb75d57b4bc8df6423a507244b9231928f46c74d9a62644cc9d3c8d` |
| `crossing-seam/arrive-5` | `8c7de6052f1bd6261e2ee783875f50fb73cb96cbebd8403362f0e4fcd5e99ab8` | `99ea526176f6cab85d3f749e0bafb1cee2d267aff2726f2c7c2361908de3049b` |
| `crowd-pleaser/hit-3` | `03c59a8dd58742a10f74d7189f4c7ecb86b3dc8e3401439548e763f4db91f90a` | `c7be139a92c83e30a2b4ec2764a0e0b47f33df063499dc180f2509b715d45041` |
| `crucible-blow/hit-iron` | `a187b0f3c08d2081ec5617431214d035d816474f288ceda2507f38403323523f + 84636f49de4a2f08c40fa0af1da2c12600359c12803d303cdae14038212bd420` | `62aadb9d40b8649ed43bd0caf52e2665c7f417bcb269d34f0f0c2acc394f3979` |
| `decapitate/hit-1` | `94ae33fc286f484dd0b9d46eeb9a57b07860bc695ad11af914f6a1bf618d7975` | `a2a24dc2c752098c1387e6b43dc888e438ab3f4248d0d2ad2027680d5c00f9a9` |
| `dragging-eddy/ground-end-3` | `4e77df3d1ed3a252b0cc8e004e333bf3af2ee7b515fc492643fe64c69574a10a` | `2aa1e4488fc07d0c65aba3d0d9f540cc8ed16d03342413f62e2744469201ba2b` |
| `dragging-eddy/ground-open-3` | `dc8f918be405b8c3fceaabffa876e3281d16fec1f81f047fcc4fc8cafb3d55a2` | `27411dfa8b33c658508b5d8077bf0df505597d36e634b6c44e4e8e2a97234c59` |
| `draw-the-veil/release-1` | `0ef56ad44f037adc6f8d38ddc71db8270722b94245fa8509a0e06a01a781bd7b` | `a4d2d8cd82fb6f688b334664653613a542115125dfae9f0bd291ce7863c85e82` |
| `drawn-ashore/release-1` | `d5499f0c8c4468942597bbd5d49539d2f416fe2965cc823eec718f28ee0ffc0d` | `a65d98f35160bbf85d3f1a168aec56dbf8479583d5a662776b1061e4ef89ba32` |
| `dread-visitation/charge-layers` | `f03f9c84fd9ae3049515160067b6f42a2e6bc4daa21cecf53e4924a0da80bf70 + 51368d69c3c32d3adc88bad5bfa8d96f9d663df567b60f572c91cedebdaf42f2 + 49a0e67b12c98218d4027d976836adbff51df8079bb83fc71d846b2a139e9eae + 2761b376439300f5a202bc84e020b553c182b5dd1160652cf2ac8e93d5bf1e56` | `6fdb62e084f1335b6a5a2b47861090a4b6c7ad770c69d09bb8a0474d5ce07156` |
| `dread-visitation/hit-layers` | `e970618de01fd1365d4bd02e5765f52fcbd37b43c6b766f16a701196447dc3cb + 59f740d1c8083dba773818a3f6497e3e8f9ca7f64201e96d899fe7d937dc9a8a + f5605381b0367fdb8599823cf81adcb3972d8c02ee70cb828a3caadede96d72e + d9ae3a9bb1410a4913c164d5a52def18963469d4bc37a684243b3003aa46d980` | `1a3357599b7e6ee4a29ee4f3bd60f90bf51dbdffb9f59b46d246a6c3131e4325` |
| `drowned-note/hit-3` | `c201ac51c409079937f20062e55006e77443b9357e285b9680fa6fc668f5262a` | `1dc139bc2121bd902f6a0859d55e7085db2db68fd982b0845b31f5aab2b91bc6` |
| `dusk-verdict/hit-wrench` | `529c95aff8db9733e9347642a40017a6a01a1464c31edfdc606537372a5a3ba8 + 79473b6a0a8edac7066d67f3ba9eaddc6e8e651014e4df6e10d0763a1edc6a05 + 7a4a9c2e7e16f74cb935f562f3215871136a8121e3d41f09e3272afe36ebb4e6` | `6105d0ce4b2704327245a39d2d3b427f1972a6feb9cc2bd000d19490715d9b19` |
| `elsewhere/charge-5` | `86bdea01abb0325638f47860dfd1d8b04a52c0e02394a81281e10e21bc0c4cd7` | `5fc92116f87782290faf83850fb290bd3bfefa54b542fa8bbc5c26bf6a42575c` |
| `elsewhere/hit-5` | `d388d70b460fe2fb32636bc149811034433d54f91627deaa6402ea4eb4ba3d0e` | `250cd252b6793001a0dc3b90660a2280cef94ac91aa149967cac8630177915cf` |
| `ember-mend/charge-2` | `1fc03405ff2f77be28832d10de06d7f16b0e1b9e59a6a7c076511a948da2f74d` | `5e75bfc3edbe3808301ead891cdf408cf7ccda1f0bd745f08077535d11ceac26` |
| `ember-mend/hit-2` | `fdeb0551d953bb8c6818482050548ad6a5a63ae71de8e5f447db1ec733fa5664` | `3c2354d8a62dd4a6be8b736d726992e996eaf915069034980a7fcbd28d42a2c5` |
| `feast-of-fear/release-oil` | `a4c5ef4041d007180f46a8ee858479761e06956f9e29133bf2bd4f4bd9464332 + f1de1d7ee49988061b3b4417118fedc4816429f1bd85fb592c3b0c4862603676` | `76d82c49beb35b30463778b9a733025fe112be0d20e048e7d4eca51312d73846` |
| `fistful-of-sand/hit-1` | `0777917f070c0e0fd37d93f162cbeaa1dec9572e59537f7977515ef70656847e` | `6eb59ae83fa95cf0f3f7d53268d1764a031f53cb598456f13292e5ac52fa7b9f` |
| `floodtide-canticle/charge-1` | `3343043c1f2945636f8993b19963e30d20a7df4e0f24897d177c092babc66d3f` | `1fd9ecaee84942fe4bc8c76ec4faf38355c6a8eebdc66a29f853a9965cdad356` |
| `flowing-stride/release-3` | `933ec31e1d1b751b362405a0c819cfd592f26df836323bdf060268d513da6eea` | `831c7e1c3c654d68113222fa14fcefebf7c7be1a6a764df3719599df688dfe0a` |
| `fold-shut/aftermath-3` | `a6663a0289b3dd7290aff27bf6c93c76dd84c618952ddc72be48c23b8e1d4c09` | `c6528a9eaa7c53f56300bd3fecce80489bb533325e0010ca0aacc749fb520a96` |
| `fold-shut/charge-3` | `1ed56b169755f74374411049a6c04daafd8e6ffbd4a175524d8f2d54b78a57bb` | `f2606998d441e63729546fc10562c0acc3c6f5410562ad96693d1695d5cdde62` |
| `fold-shut/hit-3` | `c061f858608252d26bc15743348d3329e7290f7e40524bfe800c189702eb21b9` | `f231843adef4d3113ed7fdab6cdfaf86b1de49dfcdfb72ca704e294c92695efe` |
| `freshet/hit-1` | `fd8906b158d11622456a3d3a2f6daa26204edb2c969154d45f47fc7083c0b35b` | `2133515a1d58e1e04717554b9847c58aa140545b5c88f7ffba5288c6ec7fc479` |
| `frictionless/release-3` | `7feb27f5f2babd727f20a6e9faa2088da00d0ea22df1dfd4c560a0259a33b452` | `c969280a051092c49e9f1518012717a77adf8d5bf7dc015158154925f44ef64c` |
| `funeral-march/release-layers` | `0db66d4c5f1e57c38f2c11be8155ab5501f6222737ed7d61a3ba91a10b232261 + ecfa5ba0a5ed1ac392850a95d2b003cb81f84fadeca504fab3a9939b627cf0b8 + 84af2de305f4f9995932b43147fa734c52cf96b01a0283de1a5bc1c0b9d928fc + bd22fb83f682f1be5923c756fcf60ddc07c3d1b6a3c5c0a7eeb444fc03ec956e + f03f9c84fd9ae3049515160067b6f42a2e6bc4daa21cecf53e4924a0da80bf70` | `6529f530fd100999d7d865daef0bf5a745a993ceca91648131921b1a85d1c184` |
| `gladiator-swing/hit-1` | `9bbf13b30376c031d0f5e3bbcd06ff1a888e51c7ac7f78314c93c770673f39c4` | `a43405e2ed6d754e3588e1178fe337924227b9adb2da90d4d710c72bc5ef76a4` |
| `gladiator-swing/hit-2` | `dfe5643496be9dd586ecb79e9698cac950b1d0ce03ccfa2ac9067a15c0ddd9e7` | `ddb6a96550c61dfe3245b4b445746a0039c65929af37f81c9bdf6086d2729dd0` |
| `gladiator-swing/hit-3` | `ad130a1e700920d33d303680c90dccc6efa6ac1360ce779de95ac7c60f6c79b3` | `c056172eaba9e3f145449facd38971423bada387d1b050ba8f80b0b1c3a40d0f` |
| `gloomscar/hit-rend` | `e2bb196f6261e03a4aae5a6dde509e963921f3d50ff9ca1ca43a96daeccc792e` | `6a2f02d859c742e227ac46b187a4acee835f2d27d4cce3eb1b31be9368370e5e` |
| `grave-wardens/hit-layers` | `1577b25d6fa7ade6ff6217975777e046bbd495d8e1838f52fb53a146dfa40107 + ca7ab4c23db40fcf188329c09419f8a9336263729b6312dbde8e9623f3501bcc + c4f56a4951e7a44c91d91e18afa3a6b89b1d0f9d5383a3b0b5e27d32f31ff9de + e1ca58af33d51ed87d175366c1e7c93d6817e236cde6e961b56cb131e87a8a27` | `9c5ab1e41d3e6376e80a52f3f77b855af375a271f7aa0e36c1dc80a410004ec7` |
| `gravemire/ground-open-layers` | `93aac08602aae8489a6fef540aa928b638f1a9dabf5cbd935301914289abf685 + a5caaacabe1855423b747cd56c4c2bcea43e692195ed2365c8dde5d143ed7b6c + 774526b1e17ae839ae8d5570dd05fee24e582000f896616044c69d5d6557d718 + 582dc9e08ed791edb9a03f92deea367cf5cdcda4cd0bcfbb7770b487d5905b6d + 0960a147fc0278df14e35bac4f6338054ef21e83bbb911b62442a5017a7dfcf5` | `d59d9eb5eccff4abc2cf5f400064091199398f6035cafef43c3abd592b6c37fb` |
| `gravemire/release-layers` | `c9a90de10e694b288b1d9c7997fb0789302eb5fa5441d18b25fbc882111f25bd + 8de8997d90904b704d6c98477ce860901e3fb31a005e958f38c9d6329cb70a45 + 49a0e67b12c98218d4027d976836adbff51df8079bb83fc71d846b2a139e9eae + a7614a553f1ecddcd84b7f99cb2bd6c4051af0eaa6fdefcf1ed30efe05d94e8d` | `72513bfc746a02c29a30aa7ee62789ef192ecb7862505c60f9d1332a18085b79` |
| `gravetide/release-layers` | `c9a90de10e694b288b1d9c7997fb0789302eb5fa5441d18b25fbc882111f25bd + 8247d2ecab1212b229488ef90c2ac82063fac0926a9bf11451a238b2aebe445d + 85043a108275cf65746a1964214cda1bd6cd54d24a66c00df14fd481081a148a + d9524228843cd08c1552829ec3fd6b65e9cfed5f2399b94bca63448aab866835 + e1ca58af33d51ed87d175366c1e7c93d6817e236cde6e961b56cb131e87a8a27` | `369a6b65edf8107a73e99ef33d0cb31f12fe234142295a6f80c572c5db2f7f04` |
| `grit/release-1` | `023114378d3d73c53b019f1bdef0a017cb53a9e180099b22b1a2bdaab7c24da3` | `ff28bd1a0343ce5875764e89ceafead3b51f58d43aeacdf08c0d9daa4f69e643` |
| `guardbreaker/hit-2` | `288ef1ccffc749767fe1ad56dd4012ccf5389de46000e5d3f308706383813cb3` | `80caeeef0278bb7597f58bf1d44ff60c9d2a2a770b9e9f5ce49935e9c0c25fdc` |
| `headlong/release-3` | `c88cc0ba3c6889b05d7732af4881882034b20658040e3612ae80cf69aaa19c16` | `31c983d8860d4b7bb0c16a16fb66e999eba0d7b24d7b1bc484a5360c92f413f6` |
| `hearthring/ground-end-3` | `5f8a77faa5c9f0099ebd6d2d8848170d0f42610609f694feaf906760c30280b6` | `26029f7953b73291f95561e08a7c69b8012c8c823f077763271b34ae14eb43e0` |
| `hearthring/ground-open-3` | `5b614dc4a3aa58046b4900889809fc643107d93a020624e5880c435756751dd5` | `a14fdb76ea804d9d6dd24f3262b5a8a23892753141197da2ba1c7204ea5e8aea` |
| `heel-cutter/hit-1` | `692d066aa477639e8c86ef90b858f77c66898802e3633d670dd918494f210bbc` | `4e15eddf963d6a3027c927847279ad70a4c72de3a6c7b25daee483f9858de6c5` |
| `hiltfall/hit-hammer` | `3be25b35204d21852ae0096bdaf2ec97b6fa95d8848932c8fd568c5862013936 + 9286829794bddf03a3b22cb14812028bb39137ace0865180b63e26068097fc6d` | `0216820d4726933a4d17f94242f5409784fde239486614f0e5dbbebbdc831fe8` |
| `hobbling-chain/hit-3` | `7a0940cd0fffb72b21cff4037a92ad56ed357952471e932dc48e7decc43d369d` | `3aad528baa2ec7958969107ac6f205e23094d9a89f79b65194a634d276fe5bad` |
| `hollow-brand/hit-layers` | `b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + 789d191ddbf87288e13b3d6849eb9ffb92fda10f5db2732912dd174fafa4231a + dc57fcb62d86bee12af1360e95f2dfb2a8ef459e1155468dc7ac6751f913073e + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964` | `b0130bba0f77d81bd3feed5ffdff8b4faef3821e81fb6ca9bf5821e6384b362d` |
| `hollow-of-the-wave/aura-end-3` | `2593039f41e9b5368bb72307eeddea3b4772e3ab4da7060fa75892d953aa92ad` | `5fc4e676ec1e2f56693a34cd78964198ec2ffdd34ea953c5806d4ffc590760fe` |
| `hollow-of-the-wave/release-3` | `4d5128c80096761e04a1089c176df1704515d8e1dbf9a0f967e6a95a7e42041d` | `ef1507b816df8750aff3a29b0372a02b0d624f7594683316ef749b110c90ac87` |
| `hollow-rend/hit-slash` | `b5372859e4a0cf9bb716625e16fa7b138f204ef23003478ee0eec30d7adda172` | `fabeaec2c3890ced24a76a1b4df63967fd58f0ffd675adf44c2581c57f14f161` |
| `hush-of-the-grave/hit-layers` | `e6c0659e34c1115d2ccef570b3c2b8f91c1970c1f158214b08f52767b3a3e8da + df965af0a9934e4bd845de0261de0dda8d9ee4229a17b78decdb88c968e878e7 + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + ca7ab4c23db40fcf188329c09419f8a9336263729b6312dbde8e9623f3501bcc + cffc656637950a346cea7e058dd437e573a9f8978d4f71204656c837febf36ea` | `3656caa41bb6a420cfa7768bd889bbc83994d67175123552498056f5158f8106` |
| `interrupts/release-shut` | `c97b38b4d38b8f0efb9c2ad24b6369d1e3c1f57636a3a240374f0b77f4c8c805 + da81ee115a9dc982a81e298c6452cf595f0b93552a63e62155ad51573fcd895c + 039d0efde0ef918c109cd57f09e2bb1d3d10589dd0ce0bc2c8219b016b76d617 + adbc02123f7ea1714098296a29da20b0d4e7ea7e7f052309e81d856d61527a69` | `a70aaaf6ee9b2f65413a0fc734df80cd728e19bcaca3dc2e7a344166873fa5c8` |
| `interstice/end-3` | `bd3e7f4982254007cb06e64bffe4531f5526ce89ffca495ce6ee69b50fecbb72` | `8eb811b2544dfceb1a2b25ef1cef0dc53003b81dec0b47cecef44e6b350f1340` |
| `interstice/release-3` | `bc7d22a1772a24af39659f44e943632ea32db82e197901fa22c1be42ecf15524` | `bcf2b772fb955dbe84456e5bca9d05d846b2d2341ea74ca10791454cbb142709` |
| `kiln-flash/charge-1` | `10ad9158d214b46984fb7ec13f3afdf8b297ea9e9b135a31dc2c19906d458a20` | `f12ef34aa3dbafc81b3b7dc1a624aabbd9a9397a80ada25afd41ec83f49a5a67` |
| `kiln-flash/release-1` | `6e947a90cf65d952a68cb7180d1f9ed2c1f086dcbe72bdbcb1a5525217f097f3` | `556e15e97caeed254c344c55bb736c55c372a76192afedbde20e69d6f50ea6c8` |
| `kindled-stride/release-1` | `2cdc118eefa4777ee9a12d8d5dd4182805a06907704e513164c1e597ca4ac9c4` | `c0c41c8a6c6892467210b5cd1bcb1e73f7a040d98aa82a2ff3effb5d77810234` |
| `knell/hit-layers` | `3767a7a8c1affd62aa8d46b6e127259f65fb194882be7e01b5f9e03ae7499bca + c4f56a4951e7a44c91d91e18afa3a6b89b1d0f9d5383a3b0b5e27d32f31ff9de + bce38d00edf123a45f044e5ecf0cb41b10100213c6ab5c35b4213aa7826a3ea9` | `464dd06a31c37524d50c2bb48abc39d874c72ff43700cc3853ecaf4f2ca1e8c5` |
| `knell/toll-layers` | `cd32b1e464f1fdd04bb6c198b5cb92a9fa884ad47df670f6b64839abf65ab41f + 789d191ddbf87288e13b3d6849eb9ffb92fda10f5db2732912dd174fafa4231a + cd32b1e464f1fdd04bb6c198b5cb92a9fa884ad47df670f6b64839abf65ab41f + 774526b1e17ae839ae8d5570dd05fee24e582000f896616044c69d5d6557d718 + a7614a553f1ecddcd84b7f99cb2bd6c4051af0eaa6fdefcf1ed30efe05d94e8d` | `911d0e36a98b16e7aa23310bf50874791c3a632d978cd13b18a6ed98ac6b524c` |
| `lilting-rill/hit-1` | `57fbd445a6d9ca7872ecd6b5a1c84e1717132a4ae77a7bf4f225fefb81d83528` | `ea572030637a20e38170c4729b726ed9bebab627a6e171d9a0bd2c6926e1e04d` |
| `marrow-shard/echo-layers-1` | `6a4ed875a314a25f0c8f1f92c7cba32d731430b3c1fc2371719d5c3406fbec18 + 789d191ddbf87288e13b3d6849eb9ffb92fda10f5db2732912dd174fafa4231a + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964` | `88e3347720e7128df142ff569c3acd286062532965ce4ba929582aceaecc1b74` |
| `marrow-shard/echo-layers-2` | `b3da87591d7e0481be163c3ecf251cb9f904a997c801b47cfbdd313994c2de45 + e2ce417d0be52fae099ab9945a2ff244960cc43783aa933ae6497da28adec6ec + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964` | `30f318e813e2b944f6a9e1716f693a34b934ec667e6d1654300eb1e39d2f31e4` |
| `marrow-shard/hit-layers-1` | `b3da87591d7e0481be163c3ecf251cb9f904a997c801b47cfbdd313994c2de45 + b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + 9816959c12052fba4b928dd7c1c5401773f8ea98068e5e09d32ef169bc959c28` | `599a8dcbb57bf5980cd2230b78e218ba70a77d73209375ad2575e6826eb36190` |
| `marrow-shard/hit-layers-2` | `6a4ed875a314a25f0c8f1f92c7cba32d731430b3c1fc2371719d5c3406fbec18 + b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964` | `d52fafca8bd05cdbaab7d0847c7aeb763f04799631b00b70dabbbb48f15f6836` |
| `marrow-shard/hit-layers-3` | `e90e3a034094d131f76706e03778eb54b36ff4fc947f928814ee2a322bd66541 + b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + c9017ae39f57aef41ade1d3871fecd32a3c117f9754069cec5a0da663db53f2f` | `3f59245bbc65da0e6d1e4d8e446471c61f621e67c04d07b952a92304ec94af31` |
| `marrow-shard/hit-layers-4` | `d95a71298d36ff1dcda51945f561014cda8b4d42980912b8bb40492fb8cdbf18 + b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964` | `0f25124c83ecbeb22258590ed820d55827ce3528a6de988d91f771d6e2410547` |
| `marrow-shard/release-layers-1` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + e817b090af03b72e014a76f762f25fd9d314b1b395653f620070c58633b8935a` | `9dc96a85f591c4da71c12ddfa435ef1cab7061fe2f6e0117da4b9f24a503ba36` |
| `marrow-shard/release-layers-2` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + e817b090af03b72e014a76f762f25fd9d314b1b395653f620070c58633b8935a` | `3b97e07ac48f7c7c00dadc2e76f96633a36ddc4619390b935374614bd0096a10` |
| `millwheel/hit-2` | `372878926e87cfca8ac28bd45ae6ea4edc00431d4ab0a3bec441390bb472b13f` | `ef83587f082c265c4f1105b4fe22dd38d08f9106aa551d38183a4e218d9a1429` |
| `misplace/hit-5` | `2476853d9654ccc57c35e5a2e30069cc3940ce54026994463c1d0766225977e1` | `32d7c3c55059b8ad9d60c6efd4ccb94ddf4e03d8112d5bcc81e8df9d4bce6fbe` |
| `misplace/leave-5` | `bc70b4dbfda37fb1cbbee8f3e2c081594e92d827f448afd90cc09d5c43f05c92` | `e724e85f43dbf256936b5f39d9985ad7815faa09d28287bc764876f5c2157ef9` |
| `molten-vigil/release-3` | `5be25ae2bfa6bd8745030cc95013143d646efd35a8098963c1a2e112ea074487` | `50e4811db1ea735eed84f54cc157ba8bce33e0b3f62ab0e996dbba6fc3dd84da` |
| `moonless-hour/aura-end-lid` | `f44dc0f9c782c491566f4ab923d15a51433d91f1e95aba241b5a062f718b41b5 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57` | `f39b3d8d25c5badecbd400a33e8fe0c8075ebd7af23db4adf66271b7a4fcf880` |
| `moonless-hour/release-lid` | `2ffd55bdc034a174155b6db52d0f8f97a69d2b79f41683dfda83283c44cebe6c + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 2419192620f56405829f015b958d700f8c3d45502915298f8076cbf21ad1aab5` | `8a14721dc2efee90a93ac375735b27781097d73cd77cc3cd9f60e25b2dd2fce3` |
| `moonrun/release-rush` | `6b95d2302e17f7d9c8442176817e379c4ca0ecee8277044ef292761ce3cb6a28` | `dd37d3b0d913817e3ead87887837009b7ff283f4ba553857980a8ea55a0b2a2d` |
| `mounting-swell/hit-2` | `322999ada63a18c2fd055c467fe7e5f6ed5d2632672b49a63ff7120a69ab70b2` | `7819ddbd26e2e4ba0a94c6b2eef50da592636ed79365ceb4cc9e3fd97329b694` |
| `nacre-mantle/release-1` | `fb85242080240f4f254c469d929683f2b5577e770e104e79b22cb42f1726c61d` | `b48ec925150244a5c15994413bd06c416015c748fff83ec47619cecae5011b3e` |
| `nightblade-swing/slice-1` | `76d424c0349c06f3118e32fe10b3270107348bad61dd72715beff8ab5c6b236b` | `1a887d02ad26789056432201ae66c42d1cd0517e2716032614a2b14b56fa1988` |
| `nightblade-swing/slice-2` | `41c26b4f4b0e3a5cff97fda8ee97fdee0b3ebdca28a82785a6a0d0bbfe3f2ff6` | `e6ef6397e57c1fa11e44e2f6b824a280b30bff381f8b8a783c0ee29dc1a43172` |
| `nightblade-swing/slice-3` | `19e670d230753b04b68bcd6c5f9187fa54d11ce14d373bc32445a2750743897c` | `88cfa7ddbc9ce80c058d1a88245824b8305994c73402c20caeea88905dd4cfb3` |
| `nightblade-swing/slice-4` | `5433f3880f50f153b3e31e62a80c784a279bb9052aeca9d2e75f5ba4e1aed8dd` | `b7eca8ffe2158ac8ffef7086f5d7739acc3f69171ea8b195fa70ddd14d842c6b` |
| `nightblade-swing/slice-5` | `35b2455af5b43f6d9e9f5f668a4db4563014c2e6d12db97d72213b096425b370` | `40e13a5e3ab43bd9cc6f8fd5fdc5148b320ae89644cf6caaaaa0915c86bff5b0` |
| `nightblade-swing/slice-6` | `ef5f52535df315769544e0adea7e6ca5258cbc560d615d3c32e369c6563622cd` | `7a3ce7ff178d23b9aaf56356cc62a6c00abba1294bb62f863cd37a259c083de3` |
| `nightburst/release-banners` | `17839e3599c74499faf6d012688d1ada58201b0582badfca661ac12ea5644283 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57 + 164797e79029c4bed65ff8a1bfdcb172d4432665ccdb7710d28bd90e057b8a57` | `5d4994ae1bfb4695480902f167d3cb1005681e1a0cfea2f18ac739ebc9668aab` |
| `ossuary-mantle/release-layers` | `2078d45c429a64568f217a5f9a7e44d398117201c999f631d508343648775a7c + 8f57db06dcb94da398b554944c5f627ed9874e9b13ac0df27f1e3c88f7eeb9ac + ca7ab4c23db40fcf188329c09419f8a9336263729b6312dbde8e9623f3501bcc + 8ee59abd686a6e5281f27e8c604dd22912f0d4a347da90c1308132bddb2d39c7 + f5605381b0367fdb8599823cf81adcb3972d8c02ee70cb828a3caadede96d72e` | `8fb5a56c8ef971578c68b82ff2a9afa1f90cb834e74bf0c32d1035a8224b585c` |
| `ossuary/wall-break-layers` | `cbd1813c88c5174474338aa8850aa46805c6e57e892ba1c329484a6d8d7ce12a + 7fd732774a2e6bd6aed02ae5da03b012f3c0357b660190bf598b6becb083552f + 9816959c12052fba4b928dd7c1c5401773f8ea98068e5e09d32ef169bc959c28 + 774526b1e17ae839ae8d5570dd05fee24e582000f896616044c69d5d6557d718 + dc57fcb62d86bee12af1360e95f2dfb2a8ef459e1155468dc7ac6751f913073e` | `ab12e18c02b23932eb8994473dee0ae6a3cc031d4d29ecd845f2a285ae784065` |
| `ossuary/wall-crumble-layers` | `b944ef3f50fe4a73cab44640a8330c0c3b1a4c9f0cda8989fdbd2637998f2345 + c9017ae39f57aef41ade1d3871fecd32a3c117f9754069cec5a0da663db53f2f + a7614a553f1ecddcd84b7f99cb2bd6c4051af0eaa6fdefcf1ed30efe05d94e8d` | `a04f81f454ed1e4c7e97650ac239a7242db8d42f9c37ef809cbec6ca621c70ad` |
| `ossuary/wall-rise-layers` | `25211fc3d578e05ba925e2d98bcbc0012f217cd0375effd51aad52853c5a620a + bdfb606756a8253dd0bf782cb6fe8f7d5627aba8f680f43312fda1f3989b7db3 + 7ca6b6444ef4c1b9ddcd99c7fdce1a6856d1b97e55f947b562e9b0c950e3e9fe + 86c6017b0e06216945af39617ed9b807c91e8d330a5ec41f1aa94fe5e0721273 + bce38d00edf123a45f044e5ecf0cb41b10100213c6ab5c35b4213aa7826a3ea9` | `dfcc3b26d18d0b7e7ea76006f3270085729c3cb9d04a44522906880f21f58a41` |
| `pall-of-night/ground-end-3` | `b6cbd19b800e9542b3408985e7bb7a89300d6fe2bc20e988a2eb98d6f829ac4f` | `a4cd4ab8a5ff39d9d0a665eade728f8b6e0ff690c900db4cf1cf1872027c58ab` |
| `pall-of-night/ground-open-3` | `4d42efbbf61402d73b1faeb2328b25bc6a684e5e5b0504866c15eab970428598` | `3b2575b03e8faf0deff996f6bb12adbd8f4ede71af42b61588892682a7784191` |
| `pallid-bolt/charge-layers` | `e1ca58af33d51ed87d175366c1e7c93d6817e236cde6e961b56cb131e87a8a27 + 9abeb3cc183922e6d082cba3120f82105826c5dbf7658ae3dd931b545bfdf6e0 + 49a0e67b12c98218d4027d976836adbff51df8079bb83fc71d846b2a139e9eae` | `1a4448828199e8d69b5805a1249580997cae4a9ddded6d2a6b31a01000e75153` |
| `pallid-bolt/hit-layers-1` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + cebbf18f40bd6123de822b26d3c2fb531153e8d0a20dd5293305fdd8557affc9 + f981e7a543fe5134bb99676abd0c61476d8dae3f07e87e0cb606a2e0a8e1bb19 + 93aac08602aae8489a6fef540aa928b638f1a9dabf5cbd935301914289abf685` | `8fff84b2d6b5e7a5662889b7932ca8dcd5a324099da84e28ebadfa302c3221b3` |
| `pallid-bolt/hit-layers-2` | `2b286ddeda4c89e7dc5f4efae4c80270d51e1b7b947c91962d7035c21820a42c + 1577b25d6fa7ade6ff6217975777e046bbd495d8e1838f52fb53a146dfa40107 + f03f9c84fd9ae3049515160067b6f42a2e6bc4daa21cecf53e4924a0da80bf70` | `fda4d3cf62e96f9db06b1b070712d48e45f10db28c8fbf193eaadc7dbdff73c2` |
| `pallid-bolt/hit-layers-3` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + 3eb2558314eb10a3bc45ab0bb9a1fdd267f8570f3a8570193e4f88872da750d3 + 8ee59abd686a6e5281f27e8c604dd22912f0d4a347da90c1308132bddb2d39c7 + e31e9e07e74093fa74dfefbb19a0c98ae0eec2efdbe58bfa9a0c4f3279f05fda` | `2284a772faac48dc87fc8b93ad876cc3b1473e52c7a98595194dc45a00ba2b36` |
| `pallid-bolt/hit-layers-4` | `11eb1e8d28a690baae4a280b8201332121cc4ae518e4e7aba21345eb6c7f9d54 + 7db1012ac1ec90d83b05d88d602ccc57538781d0c702a8ca0bbbe00a745cff7a + e5009385c8726848fe7c0b60f443fc8282bbfadc308c42e6ba67681aa76a01b8` | `18b8b5899dce452fd69529e9606fdc25e1a7177e5f608818d7b763d223da6eb5` |
| `pallid-bolt/hit-layers-5` | `b47fededae9f1babfbc5fc4173a1c34bde113eb15e7daf33da16d5fbc7302464 + 8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + 0fa5cdfecbe901e8c74e2550f0e58e7d36524e21b352882cfbee6e53145309d5 + dc17d2653ea77a39936684d5751511e69e16e63a36d8afd6a0d53f8e3a4b3379` | `98c2bd43bda3e49a67862c5f72f85c6be2325cf0c1f8cb5c4170587963aaea5d` |
| `pallid-bolt/hit-layers-6` | `8f57db06dcb94da398b554944c5f627ed9874e9b13ac0df27f1e3c88f7eeb9ac + 7fd732774a2e6bd6aed02ae5da03b012f3c0357b660190bf598b6becb083552f + e2ce417d0be52fae099ab9945a2ff244960cc43783aa933ae6497da28adec6ec + df965af0a9934e4bd845de0261de0dda8d9ee4229a17b78decdb88c968e878e7` | `cd3e2e7e0402ef9331920ccf77e8786077a4238d47bfa1215401cf9ce1f90ee6` |
| `pallid-bolt/release-layers-1` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + e817b090af03b72e014a76f762f25fd9d314b1b395653f620070c58633b8935a` | `910a67023d4522af6c126fc7656d44857c772a884d05c610178015e8a06781d4` |
| `pallid-bolt/release-layers-2` | `6b837438db1920e0a0db315cf5762c0f024943af683b6f759183457bc3bffd2b + 8c0c21eeea6c97b226a68420158701c031705eb67c394662ce718da858cf1236` | `adca6dc8f3bfddae7d55df8b584145686b8c71e0c75cfec730018a111a079c53` |
| `pallid-bolt/release-layers-3` | `82a2dda6495e44e42e3eee9a6de0a4879a3887ab464ab5976516539eccd6c8df + b0ed008601cefed8bff5b444aec4dacae2388fcf4baa4d400b5ec621f8ceda3e + e31e9e07e74093fa74dfefbb19a0c98ae0eec2efdbe58bfa9a0c4f3279f05fda` | `380e6cc0c75d672d85684b562113011531bb0e5ce38ec8cab8a1d4a93c264371` |
| `pallid-bolt/release-layers-4` | `0db66d4c5f1e57c38f2c11be8155ab5501f6222737ed7d61a3ba91a10b232261 + 2078d45c429a64568f217a5f9a7e44d398117201c999f631d508343648775a7c` | `d6f879ff121ec5e04e3d8d4803dcfd8937cf8c0b52ec615b5f937d866a90dc3a` |
| `pare-away/hit-5` | `895a526dc21f2aa102a513c5004e93062474226e681b1b4caed174f27fa92cca` | `dec08d01aa221399759ea3dbaeb2087ec0de26e904da29dbba98fd74cc62075c` |
| `pare-away/release-5` | `bd0266397a36a00083939598d44350efa86e2dbaf1397e9baac96185b46a1110` | `a98eaf706a96ba57ee58ec31697725413ad2a5ec5caf9e986d0be857ab1a1acd` |
| `parries/hit-1` | `20731c328dd0e56fd1cae97c397bfac6850a1c135fade3322fed37da50cc47bf` | `b708dbc547595f07df1b92af1d80bce192d1d7d873c765ab2389d098ce8a3ac8` |
| `parries/hit-2` | `fb48a8cbb37b4530dc94d860fd0159370d4176b708022f90488c1bc3244fb003` | `77014054193ad27c6596e703285826f6cf9cdd9858ca7a10df49ec0645c4b14c` |
| `parries/hit-3` | `52db5823e7ac7869dac9543c16c6b116bc5ce0d63e4d02de930875a107941c56` | `2bc681bf0a03df475f9cb31969e3bcf0f343d9fa360f201579fcd737ad7cae05` |
| `pinned-shadows/hit-stake` | `bfb5da46c5974b6b3bc615fe0d7e5ed0f0a54b9a85c3503f50e4b977e5fc8c1b + 4769629f10c476f826f6d87a9705d883942a1ad1150b1000df0a38e29ce08e70` | `ed5a03787fa9ccf288d9ca202ce162ab387abc5c2faef63f4114088fad36826a` |
| `pocket-fold/hit-6` | `82b53822070ee92fba56827bb39ebbc5a3609bc5f1c2aeded1d0430f28099467` | `7228818c1047be5fef4922fadda74d134da9a1040bce787a490bf02257889371` |
| `pommel-crack/hit-2` | `d290855c4a58610573f63cf6955a6d06ea4946adef649bc9a6828a0c8ab3a24f` | `62db05de3beb9b37a52677cd62e7a878d4453431e6f3ebd167622ceb1a51d870` |
| `quiet-severance/hit-leather` | `f51d601389979e8f37ce0d25032241ee0f80d99aae11f63da7789e18da8bc608 + f1de1d7ee49988061b3b4417118fedc4816429f1bd85fb592c3b0c4862603676 + bce2d630e23f6652dce3bb034fb9fdbb528b5f04843d359ad356ddb910ff0874` | `2d73afdf9a9b5f2b97f886d46278ff09f26429147528f86b6a06cee84982118f` |
| `reapers-crescent/release-layers` | `a7614a553f1ecddcd84b7f99cb2bd6c4051af0eaa6fdefcf1ed30efe05d94e8d + 99332f9130c53823e03f4ec6eb9d1a37928cfccebd68647dbcd730b483d2ea14 + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + 9816959c12052fba4b928dd7c1c5401773f8ea98068e5e09d32ef169bc959c28 + bce38d00edf123a45f044e5ecf0cb41b10100213c6ab5c35b4213aa7826a3ea9` | `5c64ecf330e68a34d4fdccbd083b4156eb3801107c90585fecafdcf8666f0838` |
| `reknit/release-3` | `5fc218fed14434170a3d5be7ca67e53a09e6770942ba90b91292034ae34b10ff` | `5ae62dd5f0f95c495c3b0c799c0e98fdc88131c351cc1ad7cf6d75ad31ae65ea` |
| `rend-the-ward/hit-layers` | `f0ac1a56dd4191a6539ebe430fb3d3a8352833787d4b2973cfea5e98806f3b7c + 906c0accc21f46ddd6e0e72c02eae1a3f30cfa41cbc4023bc746f22666e88753 + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + 1f466c20219f483360bf4905c4387ac24b0da0587713a4a412e3753189df0037 + 9816959c12052fba4b928dd7c1c5401773f8ea98068e5e09d32ef169bc959c28` | `e8890bab98bbc522b387c1035d08e12fcfe7643bfb9b3d2e20e84b54f35e0cef` |
| `repulse-seam/release-lance` | `3d7a520fed86162efe0dbfb00d923bc8b46d56b1e9ffca37309f1d51fc5d3099 + fdcbd56c6c1fe74aefa7b285a978d8a3934b27cd597214d407fa2b6c870d9e3b` | `f0999dda2b653f32acc7fcb786530094e2ce8619934574266f7fdfb24255a35e` |
| `requiem-spike/charge-layers` | `69452cd551732906bc3506d9caf96354b8fe92ae1b800fda3836059b6ec276aa + a13508ee6d2f44558be143a47cfbdeee9c2d396c8908c7f7f7eb9aa2fb01d596 + 438d55b5b05f7d056cdeb9af365e8ad745775a3dbf666854a8314d32132dae1f + 1fd1335bed6cb7c982a3cce2e6d4d38748466f30ba9d59c143d0266bd91dfc74 + dd97365440f4e1377639db7f5b43bdb28cb306228441baceeccfc811a1701196` | `17a41faafeb54655c6b33e2ccdaf3e88477bd60c30a5a0f84a8f24e993094592` |
| `requiem-spike/hit-layers` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + af37f2e790f7e8b2191963b40d06ca2ca5d7014e3b0010c66051de3f7f1f9be6 + 86c6017b0e06216945af39617ed9b807c91e8d330a5ec41f1aa94fe5e0721273 + 7db2b1dfa4a520b8bf92373974a3241ce90c62cfc5a7fc7437d8318018b69340 + c2c5fc5ec11507c7f5ce8de18113b8634984f7b399fdd39e0e55156c481f2666` | `1b672f0ce9a8b7a2b3d8c4a111b4eaad7ad8ca1a2ff983a9101a82ed078844c0` |
| `requiem-spike/release-layers` | `af37f2e790f7e8b2191963b40d06ca2ca5d7014e3b0010c66051de3f7f1f9be6 + f981e7a543fe5134bb99676abd0c61476d8dae3f07e87e0cb606a2e0a8e1bb19 + 7aceb4774c432a2a55c19138ed25f60368e9ad9021a9893f1bdc27f9ca6bc65d` | `020d0df1b2c0c668b7b2cf306c50492704a1dea7e09b1721f57def88ec1a064c` |
| `rescue-chain/release-1` | `fd5b183ef58e7157cd0510515ea4baf7ffdd6913f399d94d524991a2c8b86aef` | `2559c9b329ccf3e01387f3880e943983c7eff6cf4ba07d90df2457022cdaf9cd` |
| `rift-bolt/charge-1` | `ca171f60d84973cd60973afd5964933f4c202671dc82f33cbde85bf9c072cc3f` | `b79bf0c1203e7778bcdc7c59bc9c76e11cbdb25e2d61d22cc43a4df0ef28c3f7` |
| `rift-bolt/hit-1` | `9a2981b531d4895273180f2385a4e44ad44786b0314d7f432031287ef6cca414` | `2b35096650ebe5115c6a4017f37352b0c1f9a390e963288bd8087539b3f82bb9` |
| `rift-bolt/release-1` | `61bfa64dbb078577aca2da2e428774cba010be48d36cce2ec0cf13b5e8338182` | `1e519e22b96324f7e80ee8b3697e0c33fe0cba14194a427c4f0275400a2a1ba6` |
| `roar-of-the-stands/release-1` | `3640e0329efe41ee755d7f1583a0130db83bbc67c8027abf6e9267078c4b0c82` | `edc45c02d0fe2d0c21d36f325df4b54e2c4ae576c5a3f5fb94e3e56676d32bf7` |
| `rolling-breaker/charge-1` | `fb8aed27572a60b10321c62ed54f45cb00a4b93478094c81d694678e1889dcac` | `3a526ca7d0ba2a128594435c49e7d3b0221640925ded20c8b65387268b54643f` |
| `rolling-breaker/release-1` | `4ec6c2425495ff7b86863864bd48f5af8a3ca2062ba03b957148d2bcfe2df87a` | `11c0d19f46c27e04b9fd67767327908170d4677e60a36058f78560990bf3c2ac` |
| `saltlash/hit-3` | `68cafb316425c7f86b25913884d99aa62d8184a89235204cd87287256f99f32c` | `00b0adcc72b1ec6e9ac24aef86d3edc71589e6ecaec227cbb71992216aa79a6a` |
| `saltmouth/hit-2` | `36d21518fa8cf609837867fc9e2e02678634eae5ef06435ac39bd8c2f8157b8e` | `27304fe87fa2d7a316e3567038d02f275d4b4a0f352be79f055da97b545240ca` |
| `score-the-air/close-2` | `ed7ba41b4cc71bdd3f252fa0cd888b2bc38f1b0a95406e33e4118fafc3a5b7ab` | `42b3609edd5b71984b747520259f6862683cad943d34ef32401ad1802afac1b6` |
| `score-the-air/open-4` | `a8cf027f8c3ea90ce8e1ff71e19e1beafd09db502c4a2ffdbe2da6424449b385` | `b96c85c1f7f73a81ad7121e373d783d92037c0e27ab65dccba1e59bd7bd7567b` |
| `score-the-air/release-4` | `28b9e2e965d280bbb51ef36ce0ab736e6aa5775d957fd90d8fd78a4346d09ace` | `309253cbe7514427e37ceff8b4ec6940f0351f0b3f1f89dd7385387aaf1a90af` |
| `scour/hit-1` | `65a2b0f68cf5f5d844d22a3ba3c474a5796058634a5cc56a43fb414fd7bcb9ff` | `eed8bfa2775f2499bc6ea052e32e81ed3ddfc57484a8039ad6e318fa240582d2` |
| `sealed-phylactery/aura-end-layers` | `889214b362d48a4fb47fb69586d81c0e10e5b7214fc1f629fc80607d4ec64525 + 7fd732774a2e6bd6aed02ae5da03b012f3c0357b660190bf598b6becb083552f + c9a90de10e694b288b1d9c7997fb0789302eb5fa5441d18b25fbc882111f25bd + bce38d00edf123a45f044e5ecf0cb41b10100213c6ab5c35b4213aa7826a3ea9` | `403b8518ac4eda5e7fa25e162935fd9e330c923512f11f9a808eb25d358102c7` |
| `sealed-phylactery/release-layers` | `12c1145fd2a81eef9dfec486b532abef272015e271e99e5d9e731cc2facbc9fb + 3eb2558314eb10a3bc45ab0bb9a1fdd267f8570f3a8570193e4f88872da750d3 + 7ca6b6444ef4c1b9ddcd99c7fdce1a6856d1b97e55f947b562e9b0c950e3e9fe + 2761b376439300f5a202bc84e020b553c182b5dd1160652cf2ac8e93d5bf1e56 + 73770f7f3241a250d7c613b2a5abd687c091d4d884764e22d93d58c102f3ce16` | `83f7940e2d48482a9f2855238cf6668683d32b690d3dc51b75b00f6ba6b829a3` |
| `seam-collapse/crush-3` | `f2ec276b12d1e122610a6ffdb92b71159885284b3b2fd8a354826b9566214582` | `dc943c77f6b6ae1a6c2b67accb4227111b3e248021d8bfaad83d506657551882` |
| `seam-collapse/flare-3` | `7a99f13386a758027b691908e6ef2e77fb10e77c1cfb14cb9c9ff310981b695c` | `0737a605fd587d6fb6df21c737229392a333eb852e33f98abd7f25e1dc1da353` |
| `seamrend/release-1` | `cbcf2bbca50f4b10235e0392d4a7c4ce3c2eae3c02b3303601e3dbf90a910ccc` | `2a38e8c1e1e164aee468072c923d9d9249985a6efce2c629e18f95be394af024` |
| `searbrand/hit-3` | `e9866bca609b75bde9afcabcd5bed5a389bdcde322f84c75b392795dcd936710` | `4ea8cb8945a1c617ef73cbcf69b52bb9c9945483660cbf7134581609c384752f` |
| `serrated-draw/hit-2` | `0627846ae795422800cbe3022cbb47f38c99c1c4ed8a8b1503272d562ab25305` | `9b6c910b8a436ae402f9f02756ffd39d2e2e196503d50495ab076a9ed149cadb` |
| `severed-word/hit-snip` | `83db8fb8c96e439e74ba16fe182ff50434c2297771410af6c38675951b4e2b2d + 5bfa8b5abed46f0b0043b781e21213ecac0fcbd3600e41457fef50a8143d13b3` | `7b93e237789e6f42e2f3e1ec59952ba08fc1b4c47cfe942cefa57b18c4883b4a` |
| `shackle-wrap/hit-2` | `ce2f175fac4a907b2c8859b1d1af1c8c7a4e22954d3a3aa52a1b3b8216d1be9b` | `d71cb229f690e21baa3c6e0686d7791b5062fd45f428ae9c3c1fcbf77762c15b` |
| `shade-pact/release-anchor` | `bd6609c36ccebe95b571275e504db8e428e5b2b8bcf932c5a11f45802ee0a24f + 4769629f10c476f826f6d87a9705d883942a1ad1150b1000df0a38e29ce08e70` | `fe24ab82d60e46215e7847f0b993a723d2b5dbea4cbf2ef3e9ad19fa5407ddc2` |
| `shadeslip/arrive-2` | `7ee495c6d73066c14d0f465a35fe4cf94d49957922aed121a1fff2bcc2222e7b` | `42e8266fcbfaae897c72261763595a703565265cda1554e75225c8a7598ba913` |
| `shadeslip/leave-2` | `056f5153e20a5f9e855ea5b51339114449a32f2f224a7114f1f4e167e9f3f02e` | `f694a66b000c2e50cc9113e1965f2ed0b0fb3bcf1f4e7044ae85205e3b4c9da1` |
| `shoalsleep-air/aura-start-2` | `d550d114343243f04670b0cdfcb126a3c1a81852855cff72d9e08546ca6b85f4` | `44707e991e6502ff6d51934531a5ba76dd28d031f0473b34c2c2be55c6e9af8c` |
| `shoalsleep-air/charge-2` | `4cf05776251dc2be9a14a82c37428f97b96a960478113e1002bcbdfa47688123` | `25af24bf9f3e3c1f53ccfccb843ba55488022466811a5a8bf44112ef7f191d17` |
| `shroud-the-eyes/charge-1` | `a24393caf3c62655ca083bc04bf5bdb3f0f80fa301a3b9ca7c8c99bf66f6dbd6` | `04bb53805386545c8f9fa3b69b9f7472bf5d5977c61d60dac4f7600dddea827a` |
| `shroud-the-eyes/hit-1` | `7d9a9d35dad6552d42dcc138a77e241ce4d2ead4755746bcdb629d71f992714c` | `e42cd7b7bbd5328d36bbb7b8c890cb0aa364558dca7fd4805edb03286a6a3583` |
| `sink-beneath/aura-end-1` | `217f8429cab2ec6df3dcb51330c784e3a3408d9b1d691bca43b4f2d86d92945e` | `6260f396ed8d5efaf7350cec71a01233a345c8d94c1283226b2b9d02fbc36b82` |
| `sink-beneath/release-1` | `4009c4e792caebc556f359c3f240c7593026be65a78bf2185db0ae8bbc73081c` | `726ef43da26c19074c25e56a6c9a0155a0921ab3e117af38229c241f0aa519fd` |
| `skull-ringer/hit-1` | `94c64ac20ead2c919ef61363059f8db9f88be604a0da528c98a0a0194abbb83c` | `259d58ef56fb6a7d04d6629891d85006defe90bdc4db3e9281ef2b0f97af7ca3` |
| `slagburn/hit-3` | `82dd5693f3d75be29be8a4ac00e06702e5a69083df9a8eaf6f4c85470fb652e8` | `2fc4614018aac7ca4dbe74d6ed9b0dcf969281789f1ed23f15a0b2ca584fca15` |
| `slagskin/aura-end-3` | `21961fcbb7333b4ec22f34e164a61df38c5c1d2873024237ba180fe364f66d67` | `1e27e75ccf3db8513d087f1369c20b87f26fa1c84c440feede43583d023b8910` |
| `slagskin/release-3` | `dcdd58eb273974c40219dbf914c3d26c251880b7509380e0b98a74caaa32058a` | `934303e3ac2ec7a34107625f44d335d98845d50acb919e83fd33fc0f9a3c14f2` |
| `soul-spike/hit-layers-1` | `6a5258dcd8a4a0728df9164b2849aadb3e5d82a3bfaaa3db56ef52b1d683774e + 7fd732774a2e6bd6aed02ae5da03b012f3c0357b660190bf598b6becb083552f + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + f981e7a543fe5134bb99676abd0c61476d8dae3f07e87e0cb606a2e0a8e1bb19` | `b84a01c35be5104f1be44584c142bd63295929b6a6ab06851f85d3915cfb3333` |
| `soul-spike/hit-layers-2` | `e455813396132ba9d0e66c1ef9c9d15963952de45a267b8fc120a0dbfa434905 + af37f2e790f7e8b2191963b40d06ca2ca5d7014e3b0010c66051de3f7f1f9be6 + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + dc57fcb62d86bee12af1360e95f2dfb2a8ef459e1155468dc7ac6751f913073e` | `8b78cfecfbbbd106314f162bb90ea53baf2c7dff2ac0d600f995b33dcbb8ad6e` |
| `soul-spike/hit-layers-3` | `6a5258dcd8a4a0728df9164b2849aadb3e5d82a3bfaaa3db56ef52b1d683774e + ca7ab4c23db40fcf188329c09419f8a9336263729b6312dbde8e9623f3501bcc + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964` | `deecb3af65b2af3c8053a4f5289212993a3b9c55e610d804b9f4466e2335195d` |
| `soul-spike/release-layers` | `8cc6f7bd7e9bd1c50cce84cc6835f830ecb8b901175e6ffcbef5a1e361a99f83 + e817b090af03b72e014a76f762f25fd9d314b1b395653f620070c58633b8935a + f981e7a543fe5134bb99676abd0c61476d8dae3f07e87e0cb606a2e0a8e1bb19` | `14e47775b484b8c955a158e96b8fa818035a3d1d525f30c9f90cadde980678c4` |
| `soulwither/hit-layers` | `f981e7a543fe5134bb99676abd0c61476d8dae3f07e87e0cb606a2e0a8e1bb19 + 0db66d4c5f1e57c38f2c11be8155ab5501f6222737ed7d61a3ba91a10b232261 + 8b8d901326ce56da5d49a79237c68f0e01bfdbae6638a50d18183b9500907964 + fc9a28ea6fbd375f09f8a02f6a34a7193110b90698dab93c6a92daa5fcc9a40c` | `f60d670b43439fa3eb52dff213e36035dfb00240c01a1328b375f4765843f736` |
| `soundless-rift/hit-3` | `a4145bd960a1799706fcab2d31d7d48df0d9d18d60ab999f75359eace7be32aa` | `a4823e3ddef98135a774e79a2e07e0898627d90736eda687e4af4e140b49bade` |
| `spindrift-ring/release-3` | `44dd55456c3fb5fffe334ed008f449562ed4a34b3d241accbde5c326c619355c` | `134af1289d6340513e801f4e1250cfad0f68255f1e16fdf887e77b988c1af3ec` |
| `stepthrough/arrive-1` | `2b8910ac89c81bf9e371d3c4625000cf21b4552e6013162de2add250e3ae6ff6` | `487502450e1511467950bf9ad0bf48dee37068645b89c5c01d2d240df630f0ef` |
| `stepthrough/leave-1` | `3e630d7891294b9c6141ba11c1c9f1f5974c3c7442fb5b5827e2f4e84cf52b88` | `bae9fe16e62498772abf91d03e23db0fc35ae1572a158edfaaba30106d4a6410` |
| `stitch-the-vessel/charge-layers` | `9c82d318d1d86a984855c7c520b1b0653e4b9568fc484002e8f7e225e6f77b3a + 174ca113d5abae67ee2521593fe9d5a158d5b3373a5d4b632b865ae3fc5e68c4 + 49a0e67b12c98218d4027d976836adbff51df8079bb83fc71d846b2a139e9eae` | `4e6c7c22be321496421d8b62e8900f6e4ac0aab892994ff6ce06d8a4027c4e0c` |
| `stitch-the-vessel/hit-layers` | `cf6001a2942d6750602028f7a2aeadec1681194fcd5167cb451afedf0930f8d8 + df965af0a9934e4bd845de0261de0dda8d9ee4229a17b78decdb88c968e878e7 + 2b286ddeda4c89e7dc5f4efae4c80270d51e1b7b947c91962d7035c21820a42c + 0b324c8ddbc6ae093ddfe42940b7ef037db26309a4cf054de364f42344ef4249` | `e93c77db3c433d4ec57396b465a889add0192c8271e5deca42d26b7765ccec65` |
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
| `sundown/hit-iron` | `b13f8cb41675f38c6648e9740c62d54d938e0fd662e0057ecc4161445e9e1500 + eb0742e44492636e0287929d8a297815886e3f4ac1aa266058b8c052fbb2df94` | `1bd18353cc3d85751c6da91d375b96e0f1cd218506b268c865bd40612e6f2a89` |
| `sunken-bell/hit-3` | `e40b8489729f2f7933ab2bf33ae4beb018273e942c742b70798a6d31b2d47bf7` | `b5517ca1e97a4fa537bd4cd0a397c349658c78d5a1ec052ba33ce3b6a44803a1` |
| `sunwarden-swing/hit-iron1` | `377447f2527ef38a73032da029e468923cd45003f306afdea8a6dbf4774c3413 + fbddd205ce005fef5f61e1035a439b8d0d1655e7b8e202bb98487c9606f6ed18` | `13802f09463ca1ebadee959ed47f9a660ef7fea8f40244b244795e2057e8a411` |
| `sunwarden-swing/hit-iron2` | `7e8181ec7ddc780b7d2529496e94dbb8cf32aa281517b6153c4b3352ff8b0efa + 84636f49de4a2f08c40fa0af1da2c12600359c12803d303cdae14038212bd420` | `eab4e594e4a0ec6cd3e4c99ade0d65846665903f16692a740fbaca08601dfefe` |
| `sunwarden-swing/hit-iron3` | `1ab0dd4a7c6b8ce20866ef88cf3337d1d2df88dbd1f206ffab4081b918c9a45b + f8c68de625743f17c3b714dcd2782e1c58581d530894a76098427405eb3be511` | `c60d7b124be9a65cd57c2fd53cdd508b0a1628377f18605c84401a547c326f31` |
| `sweeping-cut/hit-1` | `6cea1851b8ac9cca49d6fe5c699a41b2e1c6788e95c7c588598c8005ea4c37f1` | `9fc25398c8a584290fef6ba611c10e1c4f105cd62bc471ad2e83bb5aef9f9f0f` |
| `tempered-hide/release-3` | `d9c5a768d7462d2769a81a38bee7c1bd8fc57123119e6bcecc540ce8517a944d` | `3be146ad8cdae4b0104dd9aab7fd5f93ccd57150369c0636402cb5da98d7bf15` |
| `twilight-reel/release-rip` | `434970d968a93e07660cf2b5b406e90bcb23e6c2b2e15de6024eac06b395631c + 411e8744616150e063f65b64e40b849150ac2b5dd74d094f84a3ec45eba05e75` | `82fc3c989fb04c6aac90427ca754bf8043a58f4a26b6b0823dbe400f2cc71af3` |
| `twinfang-cut/hit-steel` | `653d93a580cb3bd7f6dff976c1f31c8dfb8bf57cbf0da3088a50a4c45001b1cb + a3bc010569dfaa317e3ae08c65004faa8fb4661e4a7b201e2345409aa8d35f02 + 0896b7342d47b9d3c20212a229960a469f0d419096aafaf4ff9c36eaa02d0bb7 + b0801fc336b79f612ff865acd2701b18c5d9d629d35307f6e96c15925f562e4b` | `b9443f022692b8ae72e5254783a1b76b391c436795c835eb66bcada11f971e90` |
| `umbral-double/release-2` | `02870cca004dc6c90a8dbfcb80d7096ffcbb8d4103519988463ad7f25627003f` | `21f0f121defd70d2fd034112db0d9ad8c90d92776198de541c25b184dc818911` |
| `unchained/release-1` | `d12e8ba51562c0e329b92af5690427587f45ad54de0cd366f801f071c2d768f4` | `ffc4e13267d472a652826a92d26f27a46f630abc7500fd8613f65334eb540919` |
| `unleash-the-starved/hit-layers` | `c4f56a4951e7a44c91d91e18afa3a6b89b1d0f9d5383a3b0b5e27d32f31ff9de + 0fa5cdfecbe901e8c74e2550f0e58e7d36524e21b352882cfbee6e53145309d5 + 906c0accc21f46ddd6e0e72c02eae1a3f30cfa41cbc4023bc746f22666e88753 + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410 + 93aac08602aae8489a6fef540aa928b638f1a9dabf5cbd935301914289abf685` | `2b7b7968be7e0737f48ba9b76c330771c28b52df110f577964d8ee36cb3dfd92` |
| `unthread/hit-6` | `5c9a95fce64dfa08557ba185020fe9ab96ce64c0d9555763adb7aee67e09e4a9` | `411bd18d41d298dc7c160c682f2bd86e6d6698e7953892b58099211bf7c286c6` |
| `unthread/release-6` | `6db7754a78afb46d6eb5369ef85d3f7aff2688ed68d857c799584ee5fade1eea` | `aa7c299bff3b91992e9b68bdd5ccdde3bbaaf5eac673abff17a52b2712e152fa` |
| `vaulting-strike/ground-end-1` | `fdd296b07ce7f7b3b98c858b424b240d22587c0f8d7e1eb7b54d5decf29f8e53` | `ade84b62055c8ac1c18407fe0efed783ec06461d66af899d6be6be444c2f83e7` |
| `vaulting-strike/release-1` | `e3a8e7f6761697c90154476eb7f605483004bd93ce3a3694976d72ab647d964f` | `8684fc24c0457d18ee3379e48694fbfdaec2c0ff01050ff7d081478fa9b81821` |
| `victors-draught/release-1` | `078f0e89889c3edf9597cc641c8a8b42d6e77c7076b8d9180c83d4f77dcb9cd8` | `a67fbda72879bbc6ddee4ce6f4354a79518af982258a8f6c2a7be67daaef70fd` |
| `wall-of-flesh/aura-end-layers` | `aef79697788c61d1307f844885e68091c78a8ade854151eae41a448c3b60d891 + 7cae3f85b9d10ee783df532ac29f319ea3f9f208e7242e0a0a8e3bb2d01ad5dd + a7614a553f1ecddcd84b7f99cb2bd6c4051af0eaa6fdefcf1ed30efe05d94e8d` | `c84f2c2b403a519428d57be83fa7e7e414183253563f0ae4208d6adc3f19f337` |
| `wall-of-flesh/release-layers` | `4e905342178c8029a6fb772291858f5fa6a9cdd5fe980866e0b050048b770d9c + a874a1fabb3bba9ca65dc18b109499e0c2d7c8827b60d8b7c513e5b0fbde235f + a4e0f0f758ceea3e963b974759306f5cc61277743dd79ebe4579b70ed7905261 + 4c5ac12693620da1602735c55827a2be9465688885caef986f96ba50ae637410` | `31a53f0c73b2ab6aa71d3091ce789f8950203210738fb9bf48b089f0ee6fb66d` |
| `warp-mantle/end-3` | `7227be9f2a645015d8583b4c4b4229dab3489a6c3a23adb8f168ece3d7a45f56` | `9705a589b46a4faf20147818b027c6f96aade51e6d632c7399d4729fc09ef285` |
| `warp-mantle/release-3` | `44474f57d2070126289b9c9b74b4cb13776808ec67a583e32c4fa55f2336b361` | `dfdcd613fafb3b80bfe7a8e885dd4295ab25de38db3a54fe809eb30516f48264` |
| `wavecrest-glide/release-1` | `40f98fb37e3c4cf59a3fffdc2794bc722216501311b40a055271667d74e30605` | `0af57e530051ddefd3e37c3f86b7bb31405091deca30be91258b9cc751d3f75c` |
| `weight-of-years/hit-layers` | `e2aa3a2b3729a5cf9a00a813f3daad425687a1a960b8612219cf9d70d2be325f + 11d0b3ba22ae58afec10e237e694afc965b0cf3cc845a91c7ce92770c3cff69e + bd22fb83f682f1be5923c756fcf60ddc07c3d1b6a3c5c0a7eeb444fc03ec956e + 680d7df36d37930f220cb15115fd74e23a386e8416ef18460f94e195a304bbb0 + bce38d00edf123a45f044e5ecf0cb41b10100213c6ab5c35b4213aa7826a3ea9` | `c1eabb29e2995f3ae3651cd52f32c6ce59699e46994ad6b8570b63d5e2e523a8` |
