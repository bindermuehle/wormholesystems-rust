//! The intel dialog's reads: J-space systems by what they are, the wormhole types, and what
//! a map has written down.

use axum::Json;
use axum::extract::{Path, Query, State};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::extract::{Credentials, acting_on, require_actor, require_role_on_map};
use super::reference::{CachedJson, cached_json};
use super::{ApiError, ApiResult};
use crate::app::AppState;
use crate::maps::Role;
use crate::maps::intel::{IntelPage, IntelQuery, list_intel};
use crate::maps::system_intel::SetSystemIntel;
use crate::maps::wormhole_space::{
    WormholeSystemPage, WormholeSystemQuery, WormholeTypeInfo, find_systems, wormhole_types,
};

static WORMHOLE_TYPES_JSON: tokio::sync::OnceCell<CachedJson> = tokio::sync::OnceCell::const_new();

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_wormhole_systems))
        .routes(routes!(list_wormhole_types))
        .routes(routes!(map_intel))
        .routes(routes!(set_system_intel))
}

/// `GET /api/wormhole-systems`: wormhole systems by class, statics, effect and threat, by
/// class and then name. With a `map_id` the search also looks at that map's aliases and
/// occupiers, for its members.
#[utoipa::path(
    get,
    path = "/api/wormhole-systems",
    tag = "reference",
    params(WormholeSystemQuery),
    responses((status = 200, body = WormholeSystemPage, description = "OK"), (status = 400, response = super::BadRequest), super::MapReadErrors),
)]
pub async fn list_wormhole_systems(
    State(state): State<AppState>,
    creds: Credentials,
    Query(query): Query<WormholeSystemQuery>,
) -> ApiResult<WormholeSystemPage> {
    match query.map_id {
        Some(map_id) => {
            require_role_on_map(&state, &creds, map_id, Role::Member).await?;
        }
        None => {
            require_actor(&state.db, &creds).await?;
        }
    }
    Ok(Json(find_systems(&state.db, &query).await?))
}

/// `GET /api/wormhole-types`: every wormhole type with where it spawns, where it leads, its
/// limits and how many systems have it as a static. Reference data, so no actor check;
/// revalidated by ETag.
#[utoipa::path(
    get,
    path = "/api/wormhole-types",
    tag = "reference",
    responses((status = 200, body = Vec<WormholeTypeInfo>, description = "OK")),
    security(()),
)]
pub async fn list_wormhole_types(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<axum::response::Response, ApiError> {
    cached_json(
        &WORMHOLE_TYPES_JSON,
        &headers,
        || async { Ok(wormhole_types(&state.db).await?) },
        |types: &Vec<WormholeTypeInfo>| types.is_empty(),
    )
    .await
}

/// `GET /api/maps/{id}/intel`: the systems this map has notes, an occupier, a callout or a
/// status on, whether or not they are still drawn, latest change first. Member+, since the
/// notes are.
#[utoipa::path(
    get,
    path = "/api/maps/{id}/intel",
    tag = "systems",
    params(("id" = i64, Path, description = "The map"), IntelQuery),
    responses((status = 200, body = IntelPage, description = "OK"), super::MapReadErrors),
)]
pub async fn map_intel(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Query(query): Query<IntelQuery>,
) -> ApiResult<IntelPage> {
    require_role_on_map(&state, &creds, map_id, Role::Member).await?;
    Ok(Json(list_intel(&state.db, map_id, &query).await?))
}

/// `POST /api/maps/{id}/intel`: change a system's status, occupier, notes or callout, whether
/// or not the tab draws it. Member+, and undoable like any other change.
#[utoipa::path(
    post,
    path = "/api/maps/{id}/intel",
    tag = "systems",
    params(("id" = i64, Path, description = "The map")),
    request_body = SetSystemIntel,
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn set_system_intel(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(cmd): Json<SetSystemIntel>,
) -> ApiResult<()> {
    let actor = acting_on(&state.db, &creds, map_id, cmd.map_id).await?;
    crate::maps::system_intel::set_system_intel(&state.db, actor, cmd).await?;
    Ok(Json(()))
}
