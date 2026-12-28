//! The icon manifest, `assets/icons/manifest.json`.

use super::*;

/// One painted icon of the data (ADR 0120): its id, the class folder its
/// master lives in, what it is (`ability`, `attack`, `passive` or
/// `emblem`), the id of what it paints and its name.
struct IconEntry<'a> {
    icon: &'a str,
    pub(super) class: &'a str,
    pub(super) kind: &'static str,
    pub(super) id: &'a str,
    pub(super) name: String,
}

/// Every icon the data names, in manifest order: the abilities in spell
/// index order, then each class in data order with its weapon attack's
/// icon, its passives' and its emblem.
fn icon_entries(data: &CombatData) -> Vec<IconEntry<'_>> {
    let mut entries = Vec::new();
    for spell in data.spell_ids() {
        let ability = data.ability(spell);
        let Some(icon) = &ability.icon_id else {
            continue;
        };
        let class = data
            .owner(spell)
            .map_or(data::SHARED_ICON_FOLDER, |class| class.id.as_str());
        entries.push(IconEntry {
            icon,
            class,
            kind: "ability",
            id: &ability.id,
            name: ability.name.clone(),
        });
    }
    for class in data.classes() {
        if let Some(icon) = class.attack.as_ref().and_then(|a| a.icon_id.as_deref()) {
            entries.push(IconEntry {
                icon,
                class: &class.id,
                kind: "attack",
                id: "attack",
                name: format!("{} weapon attack", class.name),
            });
        }
        for passive in &class.passives {
            if let Some(icon) = &passive.icon_id {
                entries.push(IconEntry {
                    icon,
                    class: &class.id,
                    kind: "passive",
                    id: &passive.id,
                    name: passive.name.clone(),
                });
            }
        }
        if let Some(icon) = &class.emblem {
            entries.push(IconEntry {
                icon,
                class: &class.id,
                kind: "emblem",
                id: &class.id,
                name: format!("{} emblem", class.name),
            });
        }
    }
    entries
}

/// The icon manifest (ADR 0120): every painted icon of the data
/// ([`icon_entries`]) with the class folder its master lives in
/// (`assets/icons/source/<class>/<icon>.png` or `.jpg`; `shared` for a
/// shared ability). `scripts/prepare_icons.py` reads it.
pub(super) fn manifest(data: &CombatData) -> String {
    let mut out = format!("{{\n  \"generated\": {},\n  \"icons\": [", quote(BANNER));
    for (n, entry) in icon_entries(data).iter().enumerate() {
        let _ = write!(
            out,
            "{}\n    {{ \"icon\": {}, \"class\": {}, \"kind\": {}, \"id\": {}, \"name\": {} }}",
            if n == 0 { "" } else { "," },
            quote(entry.icon),
            quote(entry.class),
            quote(entry.kind),
            quote(entry.id),
            quote(&entry.name),
        );
    }
    out.push_str("\n  ]\n}\n");
    out
}
