//! The maps the game ships: every one is embedded in the server and in the
//! client, about a kilobyte each, so moving about never waits for a download.
//! Only their looks are loaded and freed ([ADR 0201](../../../docs/decisions/0201-one-map-at-a-time.md)).
use std::sync::OnceLock;

use serde::Deserialize;

use crate::{COLOSSEUM_JSON, MapFile, parse};

/// Every built-in map's id and file. The compiler needs the names;
/// `assets/data/maps.json` says what each map is for.
const FILES: [(&str, &str); 3] = [
    ("colosseum", COLOSSEUM_JSON),
    (
        "drowned-cathedral",
        include_str!("../../../assets/maps/drowned-cathedral.json"),
    ),
    (
        "candle-crypt",
        include_str!("../../../assets/maps/candle-crypt.json"),
    ),
];
const MAPS_JSON: &str = include_str!("../../../assets/data/maps.json");

/// One built-in map.
#[derive(Debug)]
pub struct BuiltIn {
    /// The file's name in `assets/maps`.
    pub id: &'static str,
    /// Whether players may get it: the queue draws from these and custom
    /// lobbies offer them. The others are only for testing.
    pub queue: bool,
    /// What the server's `Welcome` names the map by: the file's digest.
    pub hash: u64,
    pub map: MapFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapsJson {
    maps: Vec<MapJson>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapJson {
    id: String,
    queue: bool,
}

/// Every built-in map, parsed once. The files are validated by tests, so
/// this cannot fail.
pub fn built_ins() -> &'static [BuiltIn] {
    static MAPS: OnceLock<Vec<BuiltIn>> = OnceLock::new();
    MAPS.get_or_init(|| {
        let listed: MapsJson =
            serde_json::from_str(MAPS_JSON).expect("assets/data/maps.json is valid");
        FILES
            .iter()
            .map(|&(id, json)| BuiltIn {
                id,
                queue: listed.maps.iter().any(|map| map.id == id && map.queue),
                hash: fnv1a(json.as_bytes()),
                map: parse(json).unwrap_or_else(|errors| panic!("{id}: {errors:?}")),
            })
            .collect()
    })
}

/// The built-in map with this id.
pub fn built_in(id: &str) -> Option<&'static BuiltIn> {
    built_ins().iter().find(|map| map.id == id)
}

/// The built-in map a server's `Welcome` names.
pub fn built_in_by_hash(hash: u64) -> Option<&'static BuiltIn> {
    built_ins().iter().find(|map| map.hash == hash)
}

/// The digest both sides name a map by (64-bit FNV-1a of its file).
pub const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_the_files_and_the_table_name_the_same_maps() {
        let listed: MapsJson = serde_json::from_str(MAPS_JSON).unwrap();
        let mut listed: Vec<_> = listed.maps.into_iter().map(|map| map.id).collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/maps");
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                path.file_stem().unwrap().to_str().unwrap().to_owned()
            })
            .collect();
        let mut table: Vec<_> = built_ins().iter().map(|map| map.id.to_owned()).collect();
        listed.sort();
        files.sort();
        table.sort();
        assert_eq!(listed, table);
        assert_eq!(files, table);
    }

    #[test]
    fn the_queue_has_both_maps_and_every_map_is_found_by_its_hash() {
        let queue: Vec<_> = built_ins().iter().filter(|map| map.queue).collect();
        let ids: Vec<_> = queue.iter().map(|map| map.id).collect();
        assert_eq!(ids, ["colosseum", "drowned-cathedral"]);
        // The first is practice's and the hub's.
        assert_eq!(queue[0].map, crate::colosseum());
        for map in built_ins() {
            assert_eq!(built_in_by_hash(map.hash).unwrap().id, map.id);
            assert_eq!(built_in(map.id).unwrap().hash, map.hash);
        }
        assert!(built_in("../secret").is_none());
        assert!(built_in_by_hash(0).is_none());
    }
}
