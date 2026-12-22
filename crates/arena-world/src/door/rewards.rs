//! Rewards and loot at the door (ADR 0090): paying each rewarded account
//! of a kept match, what the page hears about it, and `GET /api/inventory`;
//! crafting at the forge, `POST /api/forge`, wearing a weapon glow,
//! `POST /api/glows` (ADR 0150), and equipping a title, `POST /api/title`
//! (ADR 0151).

use std::net::SocketAddr;
use std::sync::Arc;
use tokio::time::Instant;

use axum::Json;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use super::auth::no_store;
use super::auth::{account, limited, refusal};
use super::queue::ToClient;
use super::{Door, Metrics};
use crate::economy::{
    self, Catalogue, Facts, ItemKind, Level, Progress, Rarity, Reward, TitlePosition,
};
use crate::results::Recorded;

/// A catalogue item as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownItem {
    pub id: String,
    pub name: String,
    pub kind: ItemKind,
    pub rarity: Rarity,
    pub spell: Option<String>,
    /// A title's place beside the name (ADR 0151); only titles have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<TitlePosition>,
}

impl ShownItem {
    fn of(catalogue: &Catalogue, id: &str) -> Option<Self> {
        catalogue.item(id).map(|item| Self {
            id: item.id.clone(),
            name: item.name.clone(),
            kind: item.kind,
            rarity: item.rarity,
            spell: item.spell.clone(),
            position: item.position,
        })
    }
}

/// A drop as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownDrop {
    #[serde(flatten)]
    pub item: ShownItem,
    pub duplicate: bool,
}

/// An account's wallets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wallet {
    pub marks: u64,
    pub glory: u64,
    pub materials: u64,
    /// Glory earned this week, of `glory_cap`.
    pub glory_this_week: u64,
    pub glory_cap: u64,
}

impl Wallet {
    fn of(progress: &Progress, week: u64) -> Self {
        Self {
            marks: progress.marks,
            glory: progress.glory,
            materials: progress.materials,
            glory_this_week: if progress.glory_week == week {
                progress.glory_this_week
            } else {
                0
            },
            glory_cap: economy::GLORY_WEEKLY_CAP,
        }
    }
}

/// What one rewarded match paid, for the page's rewards screen.
pub fn rewarded_message(
    match_id: u64,
    paid: &Reward,
    before: &Progress,
    after: &Progress,
    at: u64,
) -> ToClient {
    let catalogue = Catalogue::shipped();
    ToClient::Rewarded {
        match_id: format!("{match_id:016x}"),
        experience: paid.experience,
        before: Level::of(before.experience),
        after: Level::of(after.experience),
        marks: paid.marks,
        glory: paid.glory,
        materials: paid.materials,
        first_win: paid.first_win,
        streak: paid.streak,
        glory_capped: paid.glory_capped,
        wallet: Wallet::of(after, economy::week_of(at)),
        drop: paid.drop.as_ref().and_then(|drop| {
            Some(ShownDrop {
                item: ShownItem::of(catalogue, &drop.item)?,
                duplicate: drop.duplicate,
            })
        }),
    }
}

/// Pays every rewarded account of a kept match (off the matchmaker task),
/// and tells its connections. The ledger pays each once however often the
/// result is reported.
pub(super) async fn pay(door: &Arc<Door>, recorded: &Recorded) {
    let Some(store) = door.economy.as_ref() else {
        return;
    };
    for player in &recorded.players {
        let Some(account) = player.account else {
            continue;
        };
        if !economy::rewarded(recorded, player) {
            continue;
        }
        let facts = Facts {
            ranked: recorded.ranked,
            standing: player.standing,
            at: recorded.ended,
        };
        let id = format!("match:{:016x}:{account:016x}", recorded.match_id);
        let seed = crate::ticket::random_u64();
        match store
            .grant(&id, account, facts, seed, Catalogue::shipped())
            .await
        {
            Ok(Some((paid, before, after))) => {
                Metrics::add(&door.metrics.rewards_granted, 1);
                if let Some(drop) = &paid.drop {
                    tracing::info!(rarity = drop.rarity.id(), "loot dropped");
                }
                let message =
                    rewarded_message(recorded.match_id, &paid, &before, &after, recorded.ended);
                let _ = door
                    .queue
                    .send(super::queue::Command::Rewarded { account, message })
                    .await;
            }
            Ok(None) => {}
            Err(error) => {
                Metrics::add(&door.metrics.rewards_failed, 1);
                tracing::warn!(%error, "a match reward was not paid");
            }
        }
    }
}

/// The published odds (ADR 0090), and this account's chance of an epic
/// or better on its next drop.
fn odds(progress: &Progress) -> serde_json::Value {
    let lower: u32 = economy::LOWER_SPLIT.iter().sum();
    let below_epic = economy::BASIS - economy::EPIC_BASE;
    let percent = |basis: u32| f64::from(basis) / 100.0;
    serde_json::json!({
        "drop_percent": percent(economy::DROP_CHANCE),
        "drop_win_percent": percent(economy::DROP_CHANCE_WIN),
        "guaranteed_after": economy::DRY_LIMIT,
        "rarity_percent": {
            "common": percent(below_epic * economy::LOWER_SPLIT[0] / lower),
            "uncommon": percent(below_epic * economy::LOWER_SPLIT[1] / lower),
            "rare": percent(below_epic * economy::LOWER_SPLIT[2] / lower),
            "epic": percent(economy::EPIC_BASE - economy::EPIC_BASE / economy::LEGENDARY_ONE_IN),
            "legendary": percent(economy::EPIC_BASE / economy::LEGENDARY_ONE_IN),
        },
        "epic_rise_percent": percent(economy::EPIC_RISE),
        "epic_at_most": economy::EPIC_AT_MOST,
        "epic_now_percent": percent(economy::epic_chance(progress.since_epic)),
        "legendary_of_epic": economy::LEGENDARY_ONE_IN,
    })
}

/// `GET /api/inventory`: the account's level, wallets, owned items and
/// the drop odds.
pub(super) async fn inventory(State(door): State<Arc<Door>>, headers: HeaderMap) -> Response {
    let Some(store) = door.economy.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(me) = account(&door, &headers, false).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.history_reads.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok((progress, owned)) = store.inventory(me.id).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Ok(worn) = store.worn_glows(me.id).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Ok(title) = store.worn_title(me.id).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let glows: serde_json::Map<String, serde_json::Value> = worn
        .into_iter()
        .map(|(weapon, glow)| (weapon, glow.into()))
        .collect();
    let catalogue = Catalogue::shipped();
    let items: Vec<serde_json::Value> = owned
        .iter()
        .filter_map(|owned| {
            let item = ShownItem::of(catalogue, &owned.item)?;
            let mut value = serde_json::to_value(item).ok()?;
            value["acquired"] = owned.acquired.into();
            Some(value)
        })
        .collect();
    let week = economy::week_of(super::unix_now());
    no_store(
        Json(serde_json::json!({
            "level": Level::of(progress.experience),
            "experience": progress.experience,
            "wallet": Wallet::of(&progress, week),
            "items": items,
            "catalogue_size": catalogue.items.len(),
            "odds": odds(&progress),
            "glows": glows,
            "title": { "equipped": title },
            "forge": forge_list(catalogue),
        }))
        .into_response(),
    )
}

/// What the forge makes (ADR 0150), each with its price in Materials, in
/// catalogue order.
fn forge_list(catalogue: &Catalogue) -> Vec<serde_json::Value> {
    catalogue
        .items
        .iter()
        .filter_map(|item| {
            let materials = item.forge?;
            let mut value = serde_json::to_value(ShownItem::of(catalogue, &item.id)?).ok()?;
            value["materials"] = materials.into();
            Some(value)
        })
        .collect()
}

/// `POST /api/forge` with `{"item": id}`: makes an item the forge makes for
/// its price in Materials, once (ADR 0150). Answers the item and the
/// wallets after paying.
#[derive(Debug, Deserialize)]
pub(super) struct Craft {
    item: String,
}

pub(super) async fn craft(
    State(door): State<Arc<Door>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<Craft>, axum::extract::rejection::JsonRejection>,
) -> Response {
    if limited(&door, peer, &headers) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some(store) = door.economy.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !crate::identity::cookie_allowed(&door.config.origins, &headers, true) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let Some(me) = account(&door, &headers, true).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.history_reads.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok(Json(Craft { item })) = body else {
        return refusal(StatusCode::UNPROCESSABLE_ENTITY, "bad_request", None);
    };
    let catalogue = Catalogue::shipped();
    // One forging of an item per account: owning it ends the matter.
    let id = format!("forge:{}:{item}", me.id);
    let now = super::unix_now();
    let made = store
        .acquire(&id, me.id, &item, economy::Source::Forge, now, catalogue)
        .await;
    use economy::store::Acquired;
    match made {
        Ok(Acquired::Got(progress)) => {
            let Some(shown) = ShownItem::of(catalogue, &item) else {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            };
            no_store(
                Json(serde_json::json!({
                    "item": shown,
                    "wallet": Wallet::of(&progress, economy::week_of(now)),
                }))
                .into_response(),
            )
        }
        Ok(Acquired::AlreadyDone | Acquired::AlreadyOwned) => {
            refusal(StatusCode::CONFLICT, "already_owned", None)
        }
        Ok(Acquired::TooPoor) => refusal(StatusCode::CONFLICT, "too_poor", None),
        Ok(Acquired::Unavailable(economy::Unavailable::Unknown)) => {
            refusal(StatusCode::UNPROCESSABLE_ENTITY, "unknown_item", None)
        }
        Ok(Acquired::Unavailable(_)) => {
            refusal(StatusCode::UNPROCESSABLE_ENTITY, "not_craftable", None)
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /api/glows` with `{"weapon": "<class id>.main" | "<class id>.off",
/// "glow": id | null}`: wears an owned weapon glow on that weapon, or takes
/// it off (ADR 0150).
#[derive(Debug, Deserialize)]
pub(super) struct WearGlow {
    weapon: String,
    glow: Option<String>,
}

pub(super) async fn wear_glow(
    State(door): State<Arc<Door>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<WearGlow>, axum::extract::rejection::JsonRejection>,
) -> Response {
    if limited(&door, peer, &headers) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some(store) = door.economy.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !crate::identity::cookie_allowed(&door.config.origins, &headers, true) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let Some(me) = account(&door, &headers, true).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.history_reads.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok(Json(WearGlow { weapon, glow })) = body else {
        return refusal(StatusCode::UNPROCESSABLE_ENTITY, "bad_request", None);
    };
    let worn = store
        .wear_glow(me.id, &weapon, glow.as_deref(), Catalogue::shipped())
        .await;
    match worn {
        Ok(economy::store::Worn::Done) => {
            // Everyone sees it on the fighter (ADR 0150 amended).
            super::cosmetics::restyle(&door, me.id).await;
            no_store(Json(serde_json::json!({ "weapon": weapon, "glow": glow })).into_response())
        }
        Ok(economy::store::Worn::NoSuchWeapon) => {
            refusal(StatusCode::UNPROCESSABLE_ENTITY, "no_such_weapon", None)
        }
        Ok(economy::store::Worn::NotAGlow) => {
            refusal(StatusCode::UNPROCESSABLE_ENTITY, "not_a_glow", None)
        }
        Ok(economy::store::Worn::NotOwned) => refusal(StatusCode::FORBIDDEN, "not_owned", None),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `POST /api/title` with `{"id": "<item id>" | null}`: equips a title
/// the account owns, or none (ADR 0151). Answers `200 {"equipped": id |
/// null}`; `400` (`not_an_owned_title`, or `bad_request` for a body that
/// is not one), `401` for a guest, `403` for a page of another origin.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WearTitle {
    id: Option<String>,
}

pub(super) async fn wear_title(
    State(door): State<Arc<Door>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<WearTitle>, axum::extract::rejection::JsonRejection>,
) -> Response {
    if limited(&door, peer, &headers) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some(store) = door.economy.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !crate::identity::cookie_allowed(&door.config.origins, &headers, true) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let Some(me) = account(&door, &headers, true).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.history_reads.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok(Json(WearTitle { id })) = body else {
        return refusal(StatusCode::BAD_REQUEST, "bad_request", None);
    };
    let worn = store
        .wear_title(me.id, id.as_deref(), Catalogue::shipped())
        .await;
    use economy::store::TitleWorn;
    match worn {
        Ok(TitleWorn::Done) => {
            super::cosmetics::restyle(&door, me.id).await;
            no_store(Json(serde_json::json!({ "equipped": id })).into_response())
        }
        Ok(TitleWorn::NotATitle | TitleWorn::NotOwned) => {
            refusal(StatusCode::BAD_REQUEST, "not_an_owned_title", None)
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::Drop;

    #[test]
    fn the_published_rarity_odds_add_up() {
        let odds = odds(&Progress::default());
        let rarity = odds["rarity_percent"].as_object().unwrap();
        let total: f64 = rarity.values().map(|value| value.as_f64().unwrap()).sum();
        assert!((total - 100.0).abs() < 0.05, "{total}");
        assert_eq!(rarity["legendary"], 0.5);
        assert_eq!(odds["epic_now_percent"], 4.0);
        let unlucky = Progress {
            since_epic: 20,
            ..Progress::default()
        };
        assert_eq!(super::odds(&unlucky)["epic_now_percent"], 14.0);
    }

    #[test]
    fn a_rewarded_message_names_the_drop_and_the_levels() {
        let paid = Reward {
            experience: 350,
            marks: 140,
            drop: Some(Drop {
                item: "look-rift-bolt-starfall".into(),
                rarity: Rarity::Legendary,
                duplicate: false,
            }),
            first_win: true,
            ..Reward::default()
        };
        let before = Progress {
            experience: 900,
            ..Progress::default()
        };
        let after = Progress {
            experience: 1250,
            marks: 140,
            ..Progress::default()
        };
        let message =
            serde_json::to_value(rewarded_message(0xab, &paid, &before, &after, 0)).unwrap();
        assert_eq!(message["type"], "rewarded");
        assert_eq!(message["match_id"], "00000000000000ab");
        assert_eq!(message["before"]["level"], 1);
        assert_eq!(
            message["after"],
            serde_json::json!({"level": 2, "into": 250, "needed": 1100})
        );
        assert_eq!(message["drop"]["name"], "Rift Bolt: Starfall");
        assert_eq!(message["drop"]["rarity"], "legendary");
        assert_eq!(message["drop"]["kind"], "spell_look");
        assert_eq!(message["drop"]["spell"], "Rift Bolt");
        assert_eq!(message["wallet"]["marks"], 140);
    }
}
