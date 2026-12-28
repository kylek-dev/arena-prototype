# Asset provenance: interface sounds

## Interface sounds (2026-12-24, not in this repository)

The 22 sounds that `assets/data/ui-sounds.json` names ([ADR 0197](../../docs/decisions/0197-interface-sounds.md)).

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
