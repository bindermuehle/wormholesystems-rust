//! Structures a map has written down: by hand, and from the items pilots left in them.

use crate::common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use common::app::{app, get as fetch, request_json, session_cookie};
use common::{SYS_A, member_with_role, world};
use serde_json::{Value, json};
use sqlx::PgPool;
use wormholesystems::asset_watch::Watch;
use wormholesystems::db::PgTokenStore;
use wormholesystems::esi::sso::{Sso, SsoConfig};
use wormholesystems::esi::{EsiClient, Token, TokenCache, TokenStore};
use wormholesystems::maps::history::{MapIdBody, undo};
use wormholesystems::maps::structure_intel::{
    PublicQuery, RemoveMapStructure, SightingState, StructureFields, UpdateMapStructure, add,
    add_linked, add_public, list, mine, public, seed, unseed, write_shared,
};
use wormholesystems::maps::user_settings::{self, UpdateMapUserSettings};
use wormholesystems::maps::{Actor, MapError, Role, run};
use wormholesystems::organizations::{OrganizationKind, OrganizationRef};

const STRUCTURE: i64 = 1_026_660_410_904;
const LOCKED: i64 = 1_026_660_410_905;
const OWNER: i64 = 98_000_777;
const ITEM: i64 = 1_050_000_000_001;
const OTHER: i64 = 1_050_000_000_002;
const ASSETS: &str = "esi-assets.read_assets.v1";
const NAMES: &str = "esi-universe.read_structures.v1";

/// The asset pages ESI answers with, changed between passes.
type Pages = Arc<Mutex<Vec<Value>>>;

async fn esi(pages: &Pages) -> EsiClient {
    async fn assets(
        State(pages): State<Pages>,
        Query(query): Query<std::collections::HashMap<String, usize>>,
    ) -> Result<(HeaderMap, Json<Value>), StatusCode> {
        let pages = pages.lock().expect("mutex poisoned");
        let page = pages[query.get("page").copied().unwrap_or(1) - 1].clone();
        if page.is_null() {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
        let mut headers = HeaderMap::new();
        headers.insert("x-pages", pages.len().into());
        Ok((headers, Json(page)))
    }
    async fn structure(
        axum::extract::Path(id): axum::extract::Path<i64>,
    ) -> Result<Json<Value>, StatusCode> {
        if id == LOCKED {
            return Err(StatusCode::FORBIDDEN);
        }
        Ok(Json(json!({
            "name": "Jita - Evil Lair", "owner_id": OWNER, "solar_system_id": SYS_A,
            "position": {"x": 0.0, "y": 0.0, "z": 0.0},
        })))
    }
    async fn corporation() -> Json<Value> {
        Json(
            json!({"name": "Evictors", "ticker": "EVICT", "member_count": 3,
                    "ceo_id": 1, "creator_id": 1, "tax_rate": 0.0}),
        )
    }
    let router = Router::new()
        .route("/characters/{id}/assets", get(assets))
        .route("/universe/structures/{id}", get(structure))
        .route("/corporations/{id}", get(corporation))
        .with_state(Arc::clone(pages));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test listener");
    let base = format!(
        "http://{}",
        listener.local_addr().expect("read listener address")
    );
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("serve test app");
    });
    EsiClient::with_config(reqwest::Client::new(), base, "2026-06-09")
}

async fn grant(pool: &PgPool, character_id: i64, scopes: &[&str]) {
    PgTokenStore::new(pool.clone())
        .save(
            character_id,
            &Token {
                access_token: format!("access-{character_id}"),
                refresh_token: "refresh".into(),
                expires_at: SystemTime::now() + Duration::from_mins(20),
                scopes: scopes.iter().map(ToString::to_string).collect(),
            },
        )
        .await
        .expect("save token");
}

/// One read of everybody's assets. A watch of its own each time, so nobody is waited for.
async fn pass(pool: &PgPool, pages: &Pages) {
    let sso = Sso::stub(
        reqwest::Client::new(),
        SsoConfig {
            client_id: "test".into(),
            client_secret: "test".into(),
            redirect_uri: "http://localhost/auth/callback".into(),
            scopes: Vec::new(),
        },
    );
    Watch::new(
        pool.clone(),
        Arc::new(sso),
        Arc::new(TokenCache::new()),
        esi(pages).await,
    )
    .pass()
    .await
    .expect("asset pass");
}

fn set(pages: &Pages, to: Vec<Value>) {
    *pages.lock().expect("mutex poisoned") = to;
}

fn item(item_id: i64, location_id: i64, flag: &str) -> Value {
    json!({"item_id": item_id, "location_id": location_id, "location_flag": flag,
           "location_type": if location_id > 1_000_000_000_000 { "item" } else { "station" },
           "type_id": 34, "quantity": 1, "is_singleton": false})
}

async fn state(pool: &PgPool, map_id: i64, actor: Actor) -> Option<SightingState> {
    let known = list(pool, map_id, actor.user_id).await.expect("list");
    known[0].sighting.as_ref().map(|s| s.state)
}

fn named(name: &str) -> StructureFields {
    StructureFields {
        solar_system_id: Some(SYS_A),
        name: Some(name.into()),
        ..Default::default()
    }
}

#[tokio::test]
async fn an_item_left_in_a_structure_vouches_for_it_until_it_is_lost() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    grant(&pool, w.owner.character_id, &[ASSETS, NAMES]).await;
    let pages: Pages = Arc::default();
    set(
        &pages,
        vec![
            json!([item(ITEM, STRUCTURE, "Hangar")]),
            json!([item(OTHER, LOCKED, "Hangar")]),
        ],
    );
    pass(&pool, &pages).await;

    // Both are found, page two included, and only the one that lets them in has a name.
    let found = mine(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert!(found.characters[0].reads_assets && found.characters[0].read_at.is_some());
    let names: Vec<_> = found
        .structures
        .iter()
        .map(|s| (s.structure_id, s.name.as_deref(), s.shared))
        .collect();
    assert_eq!(
        names,
        [
            (STRUCTURE, Some("Jita - Evil Lair"), false),
            (LOCKED, None, false)
        ]
    );
    assert_eq!(found.structures[0].owner.as_deref(), Some("Evictors"));
    // Nobody is told until they say so.
    assert!(
        list(&pool, w.map_id, w.owner.user_id)
            .await
            .unwrap()
            .is_empty()
    );

    let id = seed(&pool, w.owner, w.map_id, LOCKED).await.unwrap();
    // Twice is the same entry.
    assert_eq!(seed(&pool, w.owner, w.map_id, LOCKED).await.unwrap(), id);
    assert_eq!(
        state(&pool, w.map_id, w.owner).await,
        Some(SightingState::Standing)
    );

    // Half a list says nothing about what is missing from it.
    set(
        &pages,
        vec![json!([item(ITEM, STRUCTURE, "Hangar")]), Value::Null],
    );
    pass(&pool, &pages).await;
    assert_eq!(
        state(&pool, w.map_id, w.owner).await,
        Some(SightingState::Standing)
    );

    // Gone without a trace, and then there again.
    set(&pages, vec![json!([item(ITEM, STRUCTURE, "Hangar")])]);
    pass(&pool, &pages).await;
    assert_eq!(
        state(&pool, w.map_id, w.owner).await,
        Some(SightingState::Vanished)
    );
    set(&pages, vec![json!([item(OTHER, LOCKED, "Hangar")])]);
    pass(&pool, &pages).await;
    assert_eq!(
        state(&pool, w.map_id, w.owner).await,
        Some(SightingState::Standing)
    );
    // The other one came off the list with its item, which is no loss of a structure: but
    // the item is nowhere, so it is remembered as lost.
    let found = mine(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(found.structures[0].sighting.state, SightingState::Vanished);

    set(&pages, vec![json!([item(OTHER, 2004, "AssetSafety")])]);
    pass(&pool, &pages).await;
    assert_eq!(
        state(&pool, w.map_id, w.owner).await,
        Some(SightingState::AssetSafety)
    );
}

#[tokio::test]
async fn items_taken_out_of_a_private_structure_are_forgotten() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    grant(&pool, w.owner.character_id, &[ASSETS]).await;
    let pages: Pages = Arc::default();
    set(
        &pages,
        vec![json!([
            item(ITEM, STRUCTURE, "Hangar"),
            item(OTHER, LOCKED, "Hangar")
        ])],
    );
    pass(&pool, &pages).await;
    seed(&pool, w.owner, w.map_id, LOCKED).await.unwrap();

    set(
        &pages,
        vec![json!([
            item(ITEM, 60_003_760, "Hangar"),
            item(OTHER, 60_003_760, "Hangar")
        ])],
    );
    pass(&pool, &pages).await;
    let left = mine(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(left.structures.len(), 1);
    assert_eq!(left.structures[0].structure_id, LOCKED);
    assert_eq!(
        state(&pool, w.map_id, w.owner).await,
        Some(SightingState::Moved)
    );
}

#[tokio::test]
async fn a_pilot_shares_only_their_own_and_can_take_it_back() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let member = member_with_role(&pool, w.owner, w.map_id, 1002, 2001, Role::Member).await;
    let viewer = member_with_role(&pool, w.owner, w.map_id, 1003, 2001, Role::Viewer).await;
    grant(&pool, member.character_id, &[ASSETS]).await;
    grant(&pool, viewer.character_id, &[ASSETS]).await;
    let pages: Pages = Arc::default();
    set(&pages, vec![json!([item(ITEM, STRUCTURE, "Hangar")])]);
    pass(&pool, &pages).await;

    // The owner has nothing there, and a viewer may not write.
    assert!(matches!(
        seed(&pool, w.owner, w.map_id, STRUCTURE).await,
        Err(MapError::NotFound)
    ));
    assert!(matches!(
        seed(&pool, viewer, w.map_id, STRUCTURE).await,
        Err(MapError::Forbidden)
    ));
    let owners = mine(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert!(owners.structures.is_empty());

    seed(&pool, member, w.map_id, STRUCTURE).await.unwrap();
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert!(seen[0].sighting.is_some() && !seen[0].shared_by_me);
    let seen = list(&pool, w.map_id, member.user_id).await.unwrap();
    assert!(seen[0].shared_by_me);

    // Without access to the map they no longer speak to it.
    sqlx::query("update map_access set expires_at = now() where subject_id = $1")
        .bind(member.character_id)
        .execute(&pool)
        .await
        .expect("expire access");
    assert_eq!(state(&pool, w.map_id, w.owner).await, None);

    // Undoing the entry and taking the sharing back are two different things.
    unseed(&pool, member, w.map_id, STRUCTURE).await.unwrap();
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen.len(), 1);
    assert!(matches!(
        unseed(&pool, member, w.map_id, STRUCTURE).await,
        Err(MapError::NotFound)
    ));
}

#[tokio::test]
async fn one_written_down_by_hand_is_edited_removed_and_put_back() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let nowhere = StructureFields {
        name: Some("Somewhere".into()),
        ..Default::default()
    };
    assert!(matches!(
        add(&pool, w.owner, w.map_id, nowhere).await,
        Err(MapError::Validation(_))
    ));
    let owned = StructureFields {
        owner: Some(OrganizationRef {
            kind: OrganizationKind::Corporation,
            id: 2001,
        }),
        ..named("  Evil Lair ")
    };
    let id = add(&pool, w.owner, w.map_id, owned).await.unwrap();
    let before = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(before[0].fields.name.as_deref(), Some("Evil Lair"));
    assert_eq!(before[0].system.as_ref().unwrap().name, "Jita");
    assert_eq!(before[0].owner.as_ref().unwrap().name, "Corp 2001");
    let stranger = StructureFields {
        owner: Some(OrganizationRef {
            kind: OrganizationKind::Alliance,
            id: 2001,
        }),
        ..named("Evil Lair")
    };
    assert!(matches!(
        add(&pool, w.owner, w.map_id, stranger).await,
        Err(MapError::Validation(_))
    ));

    let edit = |name: &str| UpdateMapStructure {
        map_id: w.map_id,
        id,
        fields: StructureFields {
            gone: true,
            ..named(name)
        },
        structure_id: None,
        expected: Some(before[0].updated_at),
    };
    run(&pool, w.owner, edit("Renamed")).await.unwrap();
    // Opened before that save.
    assert!(matches!(
        run(&pool, w.owner, edit("Late")).await,
        Err(MapError::Conflict(_))
    ));
    let after = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(after[0].fields.name.as_deref(), Some("Renamed"));
    assert!(after[0].gone_at.is_some());

    let remove = RemoveMapStructure {
        map_id: w.map_id,
        id,
    };
    run(&pool, w.owner, remove).await.unwrap();
    assert!(
        list(&pool, w.map_id, w.owner.user_id)
            .await
            .unwrap()
            .is_empty()
    );
    undo(&pool, w.owner, MapIdBody { map_id: w.map_id })
        .await
        .unwrap();
    let back = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(
        (back[0].id, back[0].updated_at),
        (Some(id), after[0].updated_at)
    );
}

#[tokio::test]
async fn the_routes_are_the_members() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let viewer = member_with_role(&pool, w.owner, w.map_id, 1003, 2001, Role::Viewer).await;
    let owner = session_cookie(&pool, w.owner).await;
    let viewer = session_cookie(&pool, viewer).await;
    let base = format!("/api/maps/{}/structure-intel", w.map_id);

    let body = json!({"map_id": w.map_id,
                      "fields": {"solar_system_id": SYS_A, "name": "Evil Lair", "gone": false}});
    let add = format!("{base}/add");
    let refused = request_json(app(&pool), "POST", &add, Some(&viewer), body.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let added = request_json(app(&pool), "POST", &add, Some(&owner), body).await;
    assert_eq!(added.status, StatusCode::OK);
    for path in [
        base.clone(),
        format!("{base}/mine"),
        format!("{base}/public"),
    ] {
        let refused = fetch(app(&pool), &path, Some(&viewer)).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        let allowed = fetch(app(&pool), &path, Some(&owner)).await;
        assert_eq!(allowed.status, StatusCode::OK);
    }
}

#[tokio::test]
async fn what_esi_told_one_pilot_stays_with_them_and_the_maps_they_told() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let member = member_with_role(&pool, w.owner, w.map_id, 1002, 2001, Role::Member).await;
    // ESI tells the owner what it is. The member only has an item there.
    grant(&pool, w.owner.character_id, &[ASSETS, NAMES]).await;
    grant(&pool, member.character_id, &[ASSETS]).await;
    let pages: Pages = Arc::default();
    set(&pages, vec![json!([item(ITEM, STRUCTURE, "Hangar")])]);
    pass(&pool, &pages).await;
    let own = async |user_id| {
        let found = mine(&pool, w.map_id, user_id).await.unwrap();
        found.structures[0].name.clone()
    };
    assert!(own(w.owner.user_id).await.is_some());
    assert_eq!(own(member.user_id).await, None);

    // An item in it and its id are not enough to be told what somebody else knows.
    seed(&pool, member, w.map_id, STRUCTURE).await.unwrap();
    add_linked(
        &pool,
        member,
        w.map_id,
        STRUCTURE,
        StructureFields::default(),
        None,
    )
    .await
    .unwrap();
    pass(&pool, &pages).await;
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen[0].facts.name, None);
    assert_eq!(seen[0].facts.solar_system_id, None);
    assert_eq!(seen[0].facts.owner, None);
    assert_eq!(seen[0].owner, None);

    // Until the one who knows tells the map, which then keeps it.
    seed(&pool, w.owner, w.map_id, STRUCTURE).await.unwrap();
    unseed(&pool, w.owner, w.map_id, STRUCTURE).await.unwrap();
    let seen = list(&pool, w.map_id, member.user_id).await.unwrap();
    assert_eq!(seen[0].facts.name.as_deref(), Some("Jita - Evil Lair"));
    assert_eq!(seen[0].facts.owner.as_deref(), Some("Evictors"));
    assert!(own(member.user_id).await.is_some());
}

#[tokio::test]
async fn a_link_watches_for_an_item() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let member = member_with_role(&pool, w.owner, w.map_id, 1002, 2001, Role::Member).await;
    grant(&pool, member.character_id, &[ASSETS, NAMES]).await;
    let pages: Pages = Arc::default();

    let fields = named("What the link said");
    let id = add_linked(&pool, member, w.map_id, STRUCTURE, fields, None)
        .await
        .unwrap();
    let seen = list(&pool, w.map_id, member.user_id).await.unwrap();
    assert!(seen[0].sighting.is_none() && seen[0].shared_by_me);

    // An item of theirs turns up in it, and ESI tells them what it is.
    set(&pages, vec![json!([item(ITEM, STRUCTURE, "Hangar")])]);
    pass(&pool, &pages).await;
    let seen = list(&pool, w.map_id, member.user_id).await.unwrap();
    assert_eq!(
        seen[0].sighting.as_ref().map(|s| s.state),
        Some(SightingState::Standing)
    );
    assert_eq!(seen[0].facts.owner.as_deref(), Some("Evictors"));

    // Somebody else pasting it gets the same entry, and a station is no structure.
    let again = add_linked(&pool, w.owner, w.map_id, STRUCTURE, named("Other"), None).await;
    assert_eq!(again.unwrap(), id);
    let station = add_linked(&pool, w.owner, w.map_id, 60_003_760, named("Jita"), None).await;
    assert!(matches!(station, Err(MapError::Validation(_))));
}

#[tokio::test]
async fn a_pilots_own_list_goes_by_what_the_map_wrote_down() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    grant(&pool, w.owner.character_id, &[ASSETS, NAMES]).await;
    let pages: Pages = Arc::default();
    set(&pages, vec![json!([item(ITEM, LOCKED, "Hangar")])]);
    pass(&pool, &pages).await;
    let found = mine(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(found.structures[0].name, None);

    let fields = StructureFields {
        solar_system_id: Some(SYS_A),
        ..named("From its link")
    };
    add_linked(&pool, w.owner, w.map_id, LOCKED, fields, None)
        .await
        .unwrap();
    let found = mine(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(found.structures[0].name.as_deref(), Some("From its link"));
    assert_eq!(
        found.structures[0].system.as_ref().map(|s| s.id),
        Some(SYS_A)
    );
}

#[tokio::test]
async fn one_written_down_by_hand_can_be_given_its_link() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let id = add(&pool, w.owner, w.map_id, named("Evil Lair"))
        .await
        .unwrap();
    let link = |structure_id: i64| UpdateMapStructure {
        map_id: w.map_id,
        id,
        fields: named("Evil Lair"),
        structure_id: Some(structure_id),
        expected: None,
    };
    run(&pool, w.owner, link(STRUCTURE)).await.unwrap();
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen[0].structure_id, Some(STRUCTURE));
    assert!(matches!(
        run(&pool, w.owner, link(LOCKED)).await,
        Err(MapError::Validation(_))
    ));
    undo(&pool, w.owner, MapIdBody { map_id: w.map_id })
        .await
        .unwrap();
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen[0].structure_id, None);
}

#[tokio::test]
async fn an_owner_who_is_on_the_map_is_friendly() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    sqlx::raw_sql(
        "insert into alliances (id, name, ticker) values (99000001, 'Blue', 'BLUE');
         insert into corporations (id, name, ticker, alliance_id) values
             (98000001, 'Friends', 'FRND', 99000001), (98000002, 'Mates', 'MATE', 99000001),
             (98000003, 'Strangers', 'STRNG', null)",
    )
    .execute(&pool)
    .await
    .unwrap();
    for corporation in [98_000_001, 98_000_002, 98_000_003] {
        let fields = StructureFields {
            owner: Some(OrganizationRef {
                kind: OrganizationKind::Corporation,
                id: corporation,
            }),
            ..named(&corporation.to_string())
        };
        add(&pool, w.owner, w.map_id, fields).await.unwrap();
    }
    let friendly = async || {
        let mut owners: Vec<i64> = list(&pool, w.map_id, w.owner.user_id)
            .await
            .unwrap()
            .into_iter()
            .filter(|s| s.friendly)
            .filter_map(|s| Some(s.owner?.id))
            .collect();
        owners.sort_unstable();
        owners
    };
    assert_eq!(friendly().await, [0; 0]);

    // A pilot given access brings their corporation and its alliance.
    common::add_character(&pool, w.owner.user_id, 1600, 98_000_001, None).await;
    assert_eq!(friendly().await, [0; 0], "an alt gives nothing away");
    sqlx::query(
        "insert into map_access (map_id, subject_type, subject_id, role)
         values ($1, 'character', 1600, 'viewer')",
    )
    .bind(w.map_id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(friendly().await, [98_000_001, 98_000_002]);
    sqlx::query("update map_access set expires_at = now() where subject_id = 1600")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(friendly().await, [0; 0]);
}

#[tokio::test]
async fn a_public_structure_is_everybodys_to_know() {
    use wormholesystems::esi::entities::Structure;
    use wormholesystems::structures::{note_listed, store, store_public};

    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let told = |name: &str| Structure {
        name: name.into(),
        owner_id: 2001,
        solar_system_id: SYS_A,
        type_id: None,
    };
    note_listed(&pool, &[STRUCTURE, OTHER]).await.unwrap();
    store_public(&pool, STRUCTURE, &told("Jita - Open House"))
        .await
        .unwrap();
    // A pilot docked in a private one. The other listed one was never described.
    store(&pool, LOCKED, &told("Jita - Secret")).await.unwrap();

    let found = public(&pool, w.map_id, &PublicQuery::default())
        .await
        .unwrap();
    assert!(found.listed_at.is_some());
    let names: Vec<_> = found.structures.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Jita - Open House"]);
    assert_eq!(found.structures[0].owner.as_ref().map(|o| o.id), Some(2001));
    assert_eq!(found.structures[0].map_structure_id, None);

    let elsewhere = PublicQuery {
        solar_system_id: Some(common::SYS_B),
    };
    let found = public(&pool, w.map_id, &elsewhere).await.unwrap();
    assert!(found.structures.is_empty());

    let private = add_public(&pool, w.owner, w.map_id, LOCKED).await;
    assert!(matches!(private, Err(MapError::NotFound)));
    let id = add_public(&pool, w.owner, w.map_id, STRUCTURE)
        .await
        .unwrap();
    let again = add_public(&pool, w.owner, w.map_id, STRUCTURE).await;
    assert_eq!(again.unwrap(), id);
    let found = public(&pool, w.map_id, &PublicQuery::default())
        .await
        .unwrap();
    assert_eq!(found.structures[0].map_structure_id, Some(id));

    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen[0].facts.name.as_deref(), Some("Jita - Open House"));
    assert!(seen[0].facts.public && seen[0].listing.as_ref().unwrap().listed);
    // Adding it says nothing about the pilot's items.
    assert!(!seen[0].shared_by_me);

    // Off the list, the map still knows what it was.
    note_listed(&pool, &[OTHER]).await.unwrap();
    assert!(
        public(&pool, w.map_id, &PublicQuery::default())
            .await
            .unwrap()
            .structures
            .is_empty()
    );
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen[0].facts.name.as_deref(), Some("Jita - Open House"));
    assert!(!seen[0].listing.as_ref().unwrap().listed);
}

async fn share_all(pool: &PgPool, map_id: i64, actor: Actor, shared: Option<bool>) {
    let body = UpdateMapUserSettings {
        asset_structures_shared: shared,
        ..Default::default()
    };
    user_settings::update(pool, map_id, actor.user_id, &body)
        .await
        .expect("update settings");
}

#[tokio::test]
async fn a_pilot_can_share_every_structure_with_their_items() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let member = member_with_role(&pool, w.owner, w.map_id, 1002, 2001, Role::Member).await;
    grant(&pool, member.character_id, &[ASSETS, NAMES]).await;
    let pages: Pages = Arc::default();
    set(&pages, vec![json!([item(ITEM, STRUCTURE, "Hangar")])]);
    pass(&pool, &pages).await;
    let seen = async || list(&pool, w.map_id, w.owner.user_id).await.unwrap();

    share_all(&pool, w.map_id, member, Some(true)).await;
    let all = seen().await;
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].id, all[0].structure_id), (None, Some(STRUCTURE)));
    assert_eq!(all[0].facts.name.as_deref(), Some("Jita - Evil Lair"));
    assert_eq!(all[0].system.as_ref().unwrap().name, "Jita");
    assert!(!all[0].shared_by_me);
    let own = mine(&pool, w.map_id, member.user_id).await.unwrap();
    assert!(own.structures[0].shared);

    // One found later is there by itself, and one only docked in leaves again.
    set(
        &pages,
        vec![json!([
            item(ITEM, STRUCTURE, "Hangar"),
            item(OTHER, LOCKED, "Hangar")
        ])],
    );
    pass(&pool, &pages).await;
    assert_eq!(seen().await.len(), 2);
    set(
        &pages,
        vec![json!([
            item(ITEM, STRUCTURE, "Hangar"),
            item(OTHER, 60_003_760, "Hangar")
        ])],
    );
    pass(&pool, &pages).await;
    assert_eq!(seen().await.len(), 1);

    // Without access, or with the switch off, the map knows nothing of it.
    sqlx::query("update map_access set expires_at = now() where subject_id = $1")
        .bind(member.character_id)
        .execute(&pool)
        .await
        .expect("expire access");
    assert!(seen().await.is_empty());
    sqlx::query("update map_access set expires_at = null where subject_id = $1")
        .bind(member.character_id)
        .execute(&pool)
        .await
        .expect("restore access");
    assert_eq!(seen().await.len(), 1);
    share_all(&pool, w.map_id, member, Some(false)).await;
    assert!(seen().await.is_empty());
}

#[tokio::test]
async fn what_is_written_about_a_shared_structure_stays() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let member = member_with_role(&pool, w.owner, w.map_id, 1002, 2001, Role::Member).await;
    let viewer = member_with_role(&pool, w.owner, w.map_id, 1003, 2001, Role::Viewer).await;
    grant(&pool, member.character_id, &[ASSETS, NAMES]).await;
    grant(&pool, w.owner.character_id, &[ASSETS]).await;
    let pages: Pages = Arc::default();
    set(&pages, vec![json!([item(ITEM, STRUCTURE, "Hangar")])]);
    pass(&pool, &pages).await;
    let notes = || StructureFields {
        name: Some("Jita - Evil Lair".into()),
        notes: Some("Timer at downtime".into()),
        ..Default::default()
    };
    let write = async |actor| write_shared(&pool, actor, w.map_id, STRUCTURE, notes()).await;

    // Not before somebody shares it, and not by a viewer.
    assert!(matches!(write(w.owner).await, Err(MapError::NotFound)));
    share_all(&pool, w.map_id, member, Some(true)).await;
    assert!(matches!(write(viewer).await, Err(MapError::Forbidden)));
    let id = write(w.owner).await.unwrap();
    assert!(matches!(write(w.owner).await, Err(MapError::Conflict(_))));

    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!((seen.len(), seen[0].id), (1, Some(id)));
    // EVE's name is left to EVE, and the writer's own items are still theirs alone.
    assert_eq!(seen[0].fields.name, None);
    assert!(!seen[0].shared_by_me);
    assert_eq!(seen[0].sighting.as_ref().map(|s| s.characters), Some(1));

    share_all(&pool, w.map_id, member, Some(false)).await;
    let seen = list(&pool, w.map_id, w.owner.user_id).await.unwrap();
    assert_eq!(seen[0].facts.name.as_deref(), Some("Jita - Evil Lair"));
    assert_eq!(seen[0].fields.notes.as_deref(), Some("Timer at downtime"));
    assert!(seen[0].sighting.is_none());
}
