//! The intel dialog's reads: wormhole systems by what they are, the wormhole types, and
//! what a map has written down.

use crate::common;

use axum::http::StatusCode;
use common::app::{app, get, request_json, session_cookie};
use common::catalog::{seed_catalog, seed_wormhole_system};
use common::map::place;
use common::{SYS_A, SYS_B, SYS_C, member_with_role, world};
use serde_json::{Value, json};
use sqlx::PgPool;
use wormholesystems::maps::Role;
use wormholesystems::maps::SystemStatus;
use wormholesystems::maps::solar_system::{
    RemoveSystem, SetCallout, SetNotes, SetOccupier, SetStatus, remove_system, set_callout,
    set_notes, set_occupier, set_status,
};

async fn run(pool: &PgPool, statements: &[&str]) {
    for statement in statements {
        sqlx::query(sqlx::AssertSqlSafe(*statement))
            .execute(pool)
            .await
            .expect("run statement");
    }
}

/// The ids a list answers with, and its total.
async fn listed(pool: &PgPool, cookie: &str, path: &str) -> (Vec<i64>, i64) {
    let res = get(app(pool), path, Some(cookie)).await;
    assert_eq!(res.status, StatusCode::OK, "{path}");
    let ids = res.body["systems"]
        .as_array()
        .expect("systems is an array")
        .iter()
        .map(|s| s["system"]["id"].as_i64().expect("id is an integer"))
        .collect();
    (ids, res.body["total"].as_i64().expect("total"))
}

#[tokio::test]
async fn wormhole_systems_are_found_by_what_they_are() {
    const C2: i64 = 31000101;
    const C2_PULSAR: i64 = 31000102;
    const C5: i64 = 31000103;
    const ABYSSAL: i64 = 31000104;
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    seed_catalog(&pool).await;
    for (id, class) in [(C2, 2), (C2_PULSAR, 2), (C5, 5), (ABYSSAL, 19)] {
        seed_wormhole_system(&pool, id, class).await;
    }
    run(
        &pool,
        &[
            "insert into types (id, group_id, name) values (30833, 988, 'Wormhole B274')",
            "update wormhole_types set dest_class = 3 where code = 'C247'",
            "insert into wormhole_types (code, type_id, dest_class) values ('B274', 30833, 7)",
            "insert into wormhole_type_sources (wormhole_code, wormhole_class_id)
             values ('B274', 2), ('B274', 1)",
            "insert into wormhole_system_statics (solar_system_id, wormhole_code)
             values (31000101, 'C247'), (31000101, 'B274'), (31000102, 'B274')",
            "insert into wormhole_effects (name) values ('Pulsar') on conflict do nothing",
            "update wormhole_systems set effect_name = 'Pulsar', threat_level = 'high'
             where solar_system_id = 31000102",
            "update wormhole_systems set is_shattered = true, threat_level = 'critical'
             where solar_system_id = 31000103",
        ],
    )
    .await;
    let cookie = session_cookie(&pool, w.owner).await;

    for (query, expected) in [
        // Abyssal pockets are no place a hole leads to.
        ("", vec![C2, C2_PULSAR, C5]),
        ("q=000102", vec![C2_PULSAR]),
        ("classes=2", vec![C2, C2_PULSAR]),
        ("classes=2,5", vec![C2, C2_PULSAR, C5]),
        // Every static asked for has to be there, by where it leads or by its code.
        ("statics=7", vec![C2, C2_PULSAR]),
        ("statics=7,3", vec![C2]),
        ("statics=b274,C247", vec![C2]),
        ("statics=C247,7", vec![C2]),
        ("effect=Pulsar", vec![C2_PULSAR]),
        ("effect=none", vec![C2, C5]),
        ("shattered=true", vec![C5]),
        ("threat=high", vec![C2_PULSAR, C5]),
        ("threat=critical", vec![C5]),
        ("classes=2&statics=7&effect=none", vec![C2]),
    ] {
        let (ids, total) = listed(&pool, &cookie, &format!("/api/wormhole-systems?{query}")).await;
        assert_eq!(ids, expected, "{query}");
        assert_eq!(total, i64::try_from(expected.len()).unwrap(), "{query}");
    }
    // The total is of everything that matches, on any page and past the last one.
    let page = |offset| format!("/api/wormhole-systems?limit=2&offset={offset}");
    assert_eq!(listed(&pool, &cookie, &page(2)).await, (vec![C5], 3));
    assert_eq!(listed(&pool, &cookie, &page(4)).await, (vec![], 3));

    run(
        &pool,
        &[
            "insert into types (id, group_id, name) values (13, 988, 'Planet (Gas)')",
            "insert into planets (id, solar_system_id, type_id, celestial_index,
                                  pos_x, pos_y, pos_z, radius)
             values (1, 31000103, 13, 1, 149597870700, 0, 0, 1),
                    (2, 31000103, 13, 2, 0, 0, -448793612100, 1)",
            "insert into moons (id, solar_system_id, type_id, celestial_index, planet_id, radius)
             values (3, 31000103, 13, 1, 2, 1)",
        ],
    )
    .await;
    let res = get(
        app(&pool),
        "/api/wormhole-systems?classes=2,5",
        Some(&cookie),
    )
    .await;
    let bare = &res.body["systems"][0];
    assert_eq!(
        (&bare["planets"], &bare["diameter_au"]),
        (&json!(0), &Value::Null)
    );
    let c5 = &res.body["systems"][2];
    assert_eq!((&c5["planets"], &c5["moons"]), (&json!(2), &json!(1)));
    assert_eq!(c5["diameter_au"], 6.0);

    // With a map, its own words for a system are searched too, and only with it.
    let node = place(&pool, w.owner, w.map_id, C5).await;
    set_occupier(
        &pool,
        w.owner,
        SetOccupier {
            map_id: w.map_id,
            map_solar_system_id: node,
            occupier: Some("Wingspan".into()),
        },
    )
    .await
    .unwrap();
    run(
        &pool,
        &["update map_solar_systems set alias = 'Backdoor' where solar_system_id = 31000103"],
    )
    .await;
    for term in ["backd", "wingsp"] {
        let path = format!("/api/wormhole-systems?q={term}");
        assert_eq!(listed(&pool, &cookie, &path).await, (vec![], 0), "{term}");
        let path = format!("{path}&map_id={}", w.map_id);
        assert_eq!(listed(&pool, &cookie, &path).await, (vec![C5], 1), "{term}");
    }
    let viewer = member_with_role(&pool, w.owner, w.map_id, 1002, 2002, Role::Viewer).await;
    let viewer = session_cookie(&pool, viewer).await;
    let refused = get(
        app(&pool),
        &format!("/api/wormhole-systems?map_id={}", w.map_id),
        Some(&viewer),
    )
    .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);

    let bad = get(
        app(&pool),
        "/api/wormhole-systems?classes=C5",
        Some(&cookie),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let nobody = get(app(&pool), "/api/wormhole-systems", None).await;
    assert_eq!(nobody.status, StatusCode::UNAUTHORIZED);

    let types = wormholesystems::maps::wormhole_space::wormhole_types(&pool)
        .await
        .unwrap();
    let b274 = types.iter().find(|t| t.code == "B274").expect("B274");
    assert_eq!(b274.dest_class, Some(7));
    assert_eq!(b274.source_classes, vec![1, 2]);
    assert_eq!(b274.static_systems, 2);
    let k162 = types.iter().find(|t| t.code == "K162").expect("K162");
    assert_eq!((k162.dest_class, k162.static_systems), (None, 0));
}

#[tokio::test]
async fn a_map_lists_everything_it_has_written_down() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let a = place(&pool, w.owner, w.map_id, SYS_A).await;
    let b = place(&pool, w.owner, w.map_id, SYS_B).await;
    // Placed and never written about, so not intel.
    place(&pool, w.owner, w.map_id, SYS_C).await;
    set_notes(
        &pool,
        w.owner,
        SetNotes {
            map_id: w.map_id,
            map_solar_system_id: a,
            notes: Some("Farms on Sundays".into()),
            expected: None,
        },
    )
    .await
    .unwrap();
    set_occupier(
        &pool,
        w.owner,
        SetOccupier {
            map_id: w.map_id,
            map_solar_system_id: b,
            occupier: Some("Wingspan".into()),
        },
    )
    .await
    .unwrap();
    set_status(
        &pool,
        w.owner,
        SetStatus {
            map_id: w.map_id,
            map_solar_system_id: b,
            status: SystemStatus::Hostile,
        },
    )
    .await
    .unwrap();
    // Off the map, the intel stays.
    remove_system(
        &pool,
        w.owner,
        RemoveSystem {
            map_id: w.map_id,
            map_solar_system_id: a,
        },
    )
    .await
    .unwrap();

    let cookie = session_cookie(&pool, w.owner).await;
    let path = format!("/api/maps/{}/intel", w.map_id);
    for (query, expected) in [
        ("", vec![SYS_B, SYS_A]),
        ("q=sunday", vec![SYS_A]),
        ("q=wingspan", vec![SYS_B]),
        ("q=jita", vec![SYS_A]),
        ("kind=notes", vec![SYS_A]),
        ("kind=occupier", vec![SYS_B]),
        ("kind=status", vec![SYS_B]),
        ("kind=callout", vec![]),
        ("limit=1&offset=1", vec![SYS_A]),
    ] {
        let (ids, _) = listed(&pool, &cookie, &format!("{path}?{query}")).await;
        assert_eq!(ids, expected, "{query}");
    }

    set_callout(
        &pool,
        w.owner,
        SetCallout {
            map_id: w.map_id,
            map_solar_system_id: b,
            callout: Some("Gate camp".into()),
            expires_in_minutes: None,
        },
    )
    .await
    .unwrap();
    let res = get(
        app(&pool),
        &format!("{path}?solar_system_ids={SYS_B},{SYS_C}"),
        Some(&cookie),
    )
    .await;
    assert_eq!(res.body["total"], 1);
    let row = &res.body["systems"][0];
    assert_eq!(row["status"], "hostile");
    assert_eq!(row["callout"]["text"], "Gate camp");
    assert_eq!(row["map_solar_system_id"], b);
    assert_eq!(row["notes"], Value::Null);
    let bad = get(
        app(&pool),
        &format!("{path}?solar_system_ids=jita"),
        Some(&cookie),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let (ids, _) = listed(&pool, &cookie, &format!("{path}?kind=callout&q=camp")).await;
    assert_eq!(ids, vec![SYS_B]);

    // Notes are the members', and so is a list with them in it.
    let viewer = member_with_role(&pool, w.owner, w.map_id, 1002, 2002, Role::Viewer).await;
    let viewer = session_cookie(&pool, viewer).await;
    let refused = get(app(&pool), &path, Some(&viewer)).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn intel_is_written_on_a_system_whether_or_not_it_is_drawn() {
    let (pool, _db) = common::db::fresh().await;
    let w = world(&pool).await;
    let node = place(&pool, w.owner, w.map_id, SYS_A).await;
    let cookie = session_cookie(&pool, w.owner).await;
    let path = format!("/api/maps/{}/intel", w.map_id);
    let edit = async |cookie: &str, system: i64, edit: Value| {
        let body = json!({ "map_id": w.map_id, "solar_system_id": system, "edit": edit });
        request_json(app(&pool), "POST", &path, Some(cookie), body)
            .await
            .status
    };
    let known = async |system: i64| {
        let path = format!("{path}?solar_system_ids={system}");
        let res = get(app(&pool), &path, Some(&cookie)).await;
        res.body["systems"][0].clone()
    };

    for system in [SYS_A, SYS_B] {
        for change in [
            json!({ "field": "status", "status": "hostile" }),
            json!({ "field": "occupier", "occupier": " Wingspan " }),
            json!({ "field": "notes", "notes": "Farms", "expected": null }),
            json!({ "field": "callout", "callout": "Gate camp", "expires_in_minutes": 60 }),
        ] {
            assert_eq!(edit(&cookie, system, change).await, StatusCode::OK);
        }
        let row = known(system).await;
        assert_eq!(row["status"], "hostile");
        assert_eq!(row["occupying_group"], "Wingspan");
        assert_eq!(row["notes"], "Farms");
        assert!(row["notes_edited"]["by"].is_string());
        assert_eq!(row["callout"]["text"], "Gate camp");
        assert!(row["callout"]["expires_at"].is_string());

        // Written by someone else since the editor read them.
        let stale = json!({ "field": "notes", "notes": "Mine", "expected": "Older" });
        assert_eq!(edit(&cookie, system, stale).await, StatusCode::CONFLICT);
        let long =
            json!({ "field": "callout", "callout": "x".repeat(101), "expires_in_minutes": null });
        assert_eq!(edit(&cookie, system, long).await, StatusCode::BAD_REQUEST);
    }
    // One drawn here is written as its node would be, which is what the alerts read.
    assert_eq!(known(SYS_A).await["map_solar_system_id"], node);
    assert_eq!(known(SYS_B).await["map_solar_system_id"], Value::Null);

    // Undone one at a time, and only the field that was changed.
    let history = wormholesystems::maps::history::MapIdBody { map_id: w.map_id };
    wormholesystems::maps::history::undo(&pool, w.owner, history.clone())
        .await
        .unwrap();
    let row = known(SYS_B).await;
    assert_eq!(row["callout"], Value::Null);
    assert_eq!(row["notes"], "Farms");
    wormholesystems::maps::history::undo(&pool, w.owner, history.clone())
        .await
        .unwrap();
    assert_eq!(known(SYS_B).await["notes"], Value::Null);
    wormholesystems::maps::history::redo(&pool, w.owner, history)
        .await
        .unwrap();
    let row = known(SYS_B).await;
    assert_eq!(row["notes"], "Farms");
    assert_eq!(row["occupying_group"], "Wingspan");

    let status = json!({ "field": "status", "status": "friendly" });
    assert_eq!(
        edit(&cookie, 1, status.clone()).await,
        StatusCode::NOT_FOUND
    );
    let viewer = member_with_role(&pool, w.owner, w.map_id, 1002, 2002, Role::Viewer).await;
    let viewer = session_cookie(&pool, viewer).await;
    assert_eq!(edit(&viewer, SYS_B, status).await, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_system_layout_says_where_its_planets_are() {
    let (pool, _db) = common::db::fresh().await;
    world(&pool).await;
    seed_catalog(&pool).await;
    run(
        &pool,
        &[
            "insert into types (id, group_id, name) values (3797, 988, 'Sun G3'),
                 (13, 988, 'Planet (Gas)'), (2016, 988, 'Planet (Barren)'), (14, 988, 'Moon')",
            "insert into stars (id, solar_system_id, type_id, radius, spectral_class)
             values (1, 30000142, 3797, 798400000, 'G3 V')",
            // Not seeded again since the positions came: there is nowhere to draw it.
            "insert into planets (id, solar_system_id, type_id, celestial_index)
             values (9, 30000142, 13, 9)",
            "insert into planets (id, solar_system_id, type_id, celestial_index,
                                  pos_x, pos_y, pos_z, radius)
             values (3, 30000142, 13, 4, -299195741400, 0, 149597870700, 47150000),
                    (2, 30000142, 2016, 1, 0, 0, 74798935350, 5330000)",
            "insert into moons (id, solar_system_id, type_id, celestial_index, planet_id, radius)
             values (10, 30000142, 14, 1, 3, 1), (11, 30000142, 14, 2, 3, 1)",
        ],
    )
    .await;
    // Reference data, like the effects: no session needed.
    let res = get(app(&pool), "/api/systems/30000142/layout", None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["star"]["spectral_class"], "G3 V");
    let planets = res.body["planets"].as_array().unwrap();
    assert_eq!(planets.len(), 2);
    assert_eq!(planets[0]["name"], "Jita I");
    assert_eq!(planets[0]["kind"], "Barren");
    assert_eq!(planets[0]["z"], 0.5);
    assert_eq!(planets[0]["moons"], 0);
    assert_eq!(planets[1]["name"], "Jita IV");
    assert_eq!(planets[1]["x"], -2.0);
    assert_eq!(planets[1]["radius_km"], 47150.0);
    assert_eq!(planets[1]["moons"], 2);
    let nowhere = get(app(&pool), "/api/systems/1/layout", None).await;
    assert_eq!(nowhere.status, StatusCode::NOT_FOUND);
}
