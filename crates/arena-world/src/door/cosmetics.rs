//! What other players see of a player beyond their look (ADR 0151, ADR
//! 0150 amended): the display name it chose, the title it equipped and the
//! weapon glows it wears, read from the account's own records and signed
//! into its tickets (`arena_protocol::Cosmetics`), and the `restyle` that
//! shows a change in its hub world at once.

use std::sync::Arc;

use arena_protocol::{Cosmetics, MAX_WORN_GLOWS, WireClass, WornGlow, is_item_id};
use arena_sim::classes::Class;

use super::Door;
use crate::economy::{Catalogue, ItemKind};
use crate::identity::store::Account;

/// `account`'s cosmetics as its tickets carry them. The display name is the
/// one it chose, if any: a ticket fills in the handle's name otherwise, so
/// a rename shows without another read. Only an equipped title and worn
/// glows the shipped catalogue still names, as ids; a read that fails
/// shows none of that store's (never a reason to refuse play).
pub(super) async fn of(door: &Door, account: &Account) -> Cosmetics {
    let catalogue = Catalogue::shipped();
    let mut cosmetics = Cosmetics {
        name: account.chosen_name,
        ..Cosmetics::default()
    };
    let Some(economy) = door.economy.as_ref() else {
        return cosmetics;
    };
    cosmetics.title = economy
        .worn_title(account.id)
        .await
        .ok()
        .flatten()
        .filter(|title| kind_of(catalogue, title) == Some(ItemKind::Title));
    cosmetics.glows = economy
        .worn_glows(account.id)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(weapon, glow)| worn_glow(catalogue, &weapon, glow))
        .take(MAX_WORN_GLOWS)
        .collect();
    cosmetics
}

fn kind_of(catalogue: &Catalogue, id: &str) -> Option<ItemKind> {
    is_item_id(id)
        .then(|| catalogue.item(id).map(|item| item.kind))
        .flatten()
}

/// A worn glow as the wire carries it: `<class id>.main` or `.off` and a
/// weapon glow's id (any the catalogue has: none is named here).
fn worn_glow(catalogue: &Catalogue, weapon: &str, glow: String) -> Option<WornGlow> {
    let (class, hand) = weapon.split_once('.')?;
    let off = match hand {
        "main" => false,
        "off" => true,
        _ => return None,
    };
    let class = Class::from_id(class)?;
    (kind_of(catalogue, &glow) == Some(ItemKind::WeaponGlow)).then_some(WornGlow {
        class: WireClass(class),
        off,
        glow,
    })
}

/// After `account` changed its display name, title or glows: its open
/// connections carry the change into their next tickets, and any in a hub
/// world shows it there at once.
pub(super) async fn restyle(door: &Arc<Door>, account: u64) {
    let Some(identity) = door.identity.as_ref() else {
        return;
    };
    let Ok(Some(account)) = identity.store.get(account).await else {
        return;
    };
    let cosmetics = of(door, &account).await;
    let _ = door
        .queue
        .send(super::queue::Command::Restyle {
            account: account.id,
            cosmetics,
        })
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worn_glows_travel_as_class_hand_and_any_catalogue_glow() {
        let catalogue = Catalogue::shipped();
        let glow = catalogue
            .items
            .iter()
            .find(|item| item.kind == ItemKind::WeaponGlow)
            .expect("a glow")
            .id
            .clone();
        let worn = worn_glow(catalogue, "nightblade.off", glow.clone()).unwrap();
        assert_eq!(
            (worn.class.0.id(), worn.off, worn.glow.as_str()),
            ("nightblade", true, glow.as_str())
        );
        assert!(
            !worn_glow(catalogue, "nightblade.main", glow.clone())
                .unwrap()
                .off
        );
        for weapon in ["nightblade", "nightblade.both", "nobody.main", ""] {
            assert_eq!(worn_glow(catalogue, weapon, glow.clone()), None, "{weapon}");
        }
        // A title, or an id the catalogue lost, is no glow.
        assert_eq!(
            worn_glow(catalogue, "nightblade.main", "title-the-steady".into()),
            None
        );
        assert_eq!(
            worn_glow(
                catalogue,
                "nightblade.main",
                "glow-not-in-the-catalogue".into()
            ),
            None
        );
    }
}
