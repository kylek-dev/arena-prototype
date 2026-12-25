# Hub plan: the Black Minster on its crag

The hub's plan since 2026-12-24 ([ADR 0195](../docs/decisions/0195-black-minster-hub.md)).

**The idea.** A black gothic church on a crag, at the end of a viaduct, in the last light of day. Everything stands in one close under the church; past the parapets there is only air and mist, with low ridges far off.

Metres, x east, z south, the middle of the close at (0, 0). Running is 7.2 m/s. Run times are from the first arrival row at (0, 15), round the fountain where it lies in the way.

| Place | Where | Size | Run | Purpose |
| --- | --- | --- | --- | --- |
| Close | x −20 to 20, z −21 to 22 | 40 × 43 m | – | Open floor for crowds and duels, a rose laid in it in gold |
| Fountain | (0, −2) | 6 m across, 1.5 m high | 1.9 s | The rose's heart: a wide, low black basin with a rim to stand on |
| Arrival | rows at z 15, 16.6, 18.2 | 24 places, 1.6 m apart | – | Everyone appears facing the church |
| Causeway | x −7.5 to 7.5, z 19 to 32.4 | 15 × 13 m | 0.8 s | Way in from the shut gatehouse; keeps the camera clear behind arrivals |
| Black Minster | door at (0, −21), nave behind it | 24 × 25 m | 5.0 s | Centrepiece; the lit nave is open |
| Forge | (−15.5, −12), facing east | 5 × 5 m, the forge hall behind | 4.3 s | Forge station |
| Mirror | (17.2, −12), facing west | 5 × 5 m, the mirror shrine behind | 4.3 s | Mirror station |
| Training yard | x −38 to −18, z −4 to 14 | 20 × 18 m | 3.0 s | Four enemy, four healing and one tank dummy |
| Overlook | x 18 to 33, z −2 to 14 | 15 × 16 m | 3.0 s | Gathering place: fire, benches, a maple, the view |

- **Area.** About 2,400 m² walkable, against about 65,000 m² before.
- **Sight lines.** On arrival the camera stands low, so the whole church front shows, spire tips and all. The fountain stays under the door. Forge and mirror stand either side of the front, each before a building of its own with its own light: warm for the forge, cold for the mirror.
- **The crag.** One closed mass: buttressed footings under every outer wall, going 13 m down into rock that starts inside them and falls away 70 m into the mist. Nothing is hollow from any camera.
- **The world beyond.** Parapets are about 1.2 m high, so the drop and the mist show all round. The ridges lie low and far, and the spires own the skyline. A waterfall leaves the crag below the church and falls into the mist, seen from the overlook.
- **Light.** Low, warm sun from the south-west on the church front; cold sky light in the shade; fires at the braziers, forge, overlook and altar.
- **Ground.** Flat, as the rules need: no steps in anyone's way.
- **Dressing.** In clusters against walls and buildings, never evenly spaced: the smith's corner (bench, casks, crates, well), graves by the church's east side, hedges and topiaries by the church front and the shrine, racks, hay, sacks and a cart round the yard, benches, hedges and flower boxes at the overlook. Three maples: two beside the arrivals, one at the overlook. The axis, the duelling floor, the arrivals and the stations' places stay clear.
- **No severed or gripping hands** or other body parts on anything (the user, 2026-12-24).
- **Air.** Mist takes the far stone into the horizon's colour; the low sun stands in it in faint shafts over the court, through the yard's arches and through the church's western windows.

## Names to bind to

These names stay, for sounds and anything else tied to a place. A model's places are its entries in `assets/hub/buildings.json` (`at`: x, z), the maples' and dummies' are in `crates/arena-sim/src/hub.rs`.

| Feature | Name | Where |
| --- | --- | --- |
| Fountain | `rose-fountain` | (0, −2), water at 0.4 m and in the bowl at 1.0 m |
| Waterfall | entity `Hub waterfall` | leaves the crag at (30.0, −25.9), falls out of sight |
| Fires, standing | `close-brazier` | six places in `buildings.json`, flames about 1.6 m up |
| Fire, overlook | `vigil-fire` | (26.5, 6) |
| Candles | `black-minster`, `memorials`, `chest-tomb` | altar at about (0, −41); the graves |
| Lamps | `close-lamp` | seven places in `buildings.json`, flame 3.4 m up |
| Trees | `maple-tree` | (−16.5, 14.5), (16.5, 14.5), (30.6, 11.4) |
| Forge station | `forge` in `assets/hub/stations.json` | (−15.5, −12) |
| Mirror station | `mirror` in `assets/hub/stations.json` | (17.2, −12) |
| Church, open nave | `black-minster` | z −22 to −45, x −5 to 5: indoors |
| Practice dummies | `training-dummy`, `iron-dummy` | the yard |

Each fire, candle and cold light is also an empty named `fx-fire`, `fx-candle`, `fx-cold` or `fx-lamp` (light, no flame) inside its model, at the exact flame.
