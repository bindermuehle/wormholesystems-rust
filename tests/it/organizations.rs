//! Searching corporations and alliances: what is known, then what EVE adds.

use crate::common;

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use axum::extract::{Path, Query};
use axum::routing::{get, post};
use axum::{Json, Router};
use common::world;
use serde_json::{Value, json};
use sqlx::PgPool;
use wormholesystems::db::PgTokenStore;
use wormholesystems::esi::sso::{Sso, SsoConfig};
use wormholesystems::esi::{EsiClient, Token, TokenCache, TokenStore};
use wormholesystems::organizations::{OrganizationLookup, lookup, search};

const KNOWN: i64 = 98_000_001;
const UNKNOWN: i64 = 98_000_002;
const ALLIANCE: i64 = 99_000_001;

/// An EVE with one corporation, `Hoot Patrol`, and one alliance, `Hoot`.
async fn esi() -> EsiClient {
    async fn named(Json(names): Json<Vec<String>>) -> Json<Value> {
        Json(match names[0].to_lowercase().as_str() {
            "hoot patrol" => json!({"corporations": [{"id": UNKNOWN, "name": "Hoot Patrol"}]}),
            _ => json!({}),
        })
    }
    async fn containing(Query(query): Query<HashMap<String, String>>) -> Json<Value> {
        assert_eq!(query["search"], "hoot");
        Json(match query["categories"].as_str() {
            "corporation" => json!({"corporation": [UNKNOWN]}),
            _ => json!({"alliance": [ALLIANCE]}),
        })
    }
    async fn corporation(Path(id): Path<i64>) -> Json<Value> {
        assert_eq!(id, UNKNOWN);
        Json(
            json!({"name": "Hoot Patrol", "ticker": "HOOTP", "member_count": 3, "ceo_id": 1,
                    "creator_id": 1, "tax_rate": 0.0}),
        )
    }
    async fn alliance() -> Json<Value> {
        Json(
            json!({"name": "Hoot", "ticker": "OWL", "creator_corporation_id": UNKNOWN,
                    "creator_id": 1, "date_founded": "2020-01-01T00:00:00Z"}),
        )
    }
    let router = Router::new()
        .route("/universe/ids", post(named))
        .route("/characters/{id}/search", get(containing))
        .route("/corporations/{id}", get(corporation))
        .route("/alliances/{id}", get(alliance));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test listener");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("serve");
    });
    EsiClient::with_config(reqwest::Client::new(), base, "2026-06-09")
}

async fn know(pool: &PgPool, id: i64, name: &str, ticker: &str) {
    sqlx::query("insert into corporations (id, name, ticker) values ($1, $2, $3)")
        .bind(id)
        .bind(name)
        .bind(ticker)
        .execute(pool)
        .await
        .expect("insert a corporation");
}

async fn ask(pool: &PgPool, user_id: i64, term: &str) -> OrganizationLookup {
    let sso = Sso::stub(
        reqwest::Client::new(),
        SsoConfig {
            client_id: "test".into(),
            client_secret: "test".into(),
            redirect_uri: "http://localhost/auth/callback".into(),
            scopes: Vec::new(),
        },
    );
    lookup(pool, &sso, &TokenCache::new(), &esi().await, user_id, term)
        .await
        .expect("lookup")
}

fn names(found: &OrganizationLookup) -> Vec<&str> {
    found
        .organizations
        .iter()
        .map(|o| o.name.as_str())
        .collect()
}

#[tokio::test]
async fn the_closest_name_or_ticker_comes_first() {
    let (pool, _db) = common::db::fresh().await;
    know(&pool, KNOWN, "The Evictors", "EVICT").await;
    know(&pool, KNOWN + 1, "Evict", "XX").await;
    know(&pool, KNOWN + 2, "Evicting People", "YY").await;
    know(&pool, KNOWN + 3, "100% Legit", "LEGIT").await;
    // An NPC corporation owns no structure.
    know(&pool, 1_000_001, "Evictions Department", "NPC").await;
    let found = |term: &'static str| {
        let pool = pool.clone();
        async move {
            let found = search(&pool, term).await.expect("search");
            found.into_iter().map(|o| o.name).collect::<Vec<_>>()
        }
    };
    assert_eq!(
        found(" evict ").await,
        ["Evict", "The Evictors", "Evicting People"]
    );
    assert_eq!(found("0%").await, ["100% Legit"]);
    assert!(found("%%").await.is_empty() && found("e").await.is_empty());
}

#[tokio::test]
async fn eve_is_asked_for_the_rest() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    know(&pool, KNOWN, "Owls say Hoot", "OSH").await;

    // Nobody granted the search, so only an exact name finds more.
    let found = ask(&pool, w.owner.user_id, "hoot").await;
    assert!(!found.by_part);
    assert_eq!(names(&found), ["Owls say Hoot"]);

    PgTokenStore::new(pool.clone())
        .save(
            w.owner.character_id,
            &Token {
                access_token: "access".into(),
                refresh_token: "refresh".into(),
                expires_at: SystemTime::now() + Duration::from_mins(20),
                scopes: vec!["esi-search.search_structures.v1".into()],
            },
        )
        .await
        .expect("save token");
    let found = ask(&pool, w.owner.user_id, "hoot").await;
    assert!(found.by_part);
    assert_eq!(names(&found), ["Hoot", "Hoot Patrol", "Owls say Hoot"]);
    // Kept, so the next one to type it has it at once.
    assert_eq!(search(&pool, "HOOTP").await.unwrap()[0].id, UNKNOWN);
}

#[tokio::test]
async fn an_exact_name_needs_no_permission() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let found = ask(&pool, w.owner.user_id, "Hoot PATROL").await;
    assert!(!found.by_part);
    assert_eq!(names(&found), ["Hoot Patrol"]);
}
