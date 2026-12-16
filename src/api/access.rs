//! Who may see a map and what they may do there: grants, ownership, and the share
//! tokens that let somebody watch without an account.

use super::extract::Credentials;
use axum::Json;
use axum::extract::{Path, Query, State};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::ApiResult;
use super::extract::{acting_on, require_actor};
use super::reference::SearchQuery;
use crate::access_subjects::{self, AccessSubject, AccessSubjectLookup};
use crate::app::AppState;
use crate::maps::access::{AccessEntry, RevokeAccess, SetAccess};

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search_access_subjects))
        .routes(routes!(lookup_access_subjects))
        .routes(routes!(list_access))
        .routes(routes!(set_access))
        .routes(routes!(revoke_access))
        .routes(routes!(transfer_ownership))
        .routes(routes!(rotate_share_token, revoke_share_token))
}

/// `GET /api/access-subjects/search?q=`: the characters, corporations and alliances the app
/// knows whose name or ticker contains it, or whose id it is, best match first. Fast enough
/// for every keystroke.
#[utoipa::path(
    get,
    path = "/api/access-subjects/search",
    tag = "access",
    params(SearchQuery),
    responses((status = 200, body = Vec<AccessSubject>, description = "OK"), super::AuthedErrors),
)]
pub async fn search_access_subjects(
    State(state): State<AppState>,
    creds: Credentials,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<AccessSubject>> {
    require_actor(&state.db, &creds).await?;
    Ok(Json(access_subjects::search(&state.db, &query.q).await?))
}

/// `GET /api/access-subjects/lookup?q=`: the same search after asking EVE for the ones the
/// app does not know yet. By part of a name if one of the caller's characters granted
/// `esi-search.search_structures.v1`, otherwise only for this exact name or id. From three
/// letters.
#[utoipa::path(
    get,
    path = "/api/access-subjects/lookup",
    tag = "access",
    params(SearchQuery),
    responses((status = 200, body = AccessSubjectLookup, description = "OK"), super::AuthedErrors),
)]
pub async fn lookup_access_subjects(
    State(state): State<AppState>,
    creds: Credentials,
    Query(query): Query<SearchQuery>,
) -> ApiResult<AccessSubjectLookup> {
    let actor = require_actor(&state.db, &creds).await?;
    Ok(Json(
        access_subjects::lookup(
            &state.db,
            &state.sso,
            &state.tokens,
            &state.esi,
            actor.user_id,
            &query.q,
        )
        .await?,
    ))
}

/// `GET /api/maps/{id}/access`, who can see this map, and at what role. Viewer+.
#[utoipa::path(
    get,
    path = "/api/maps/{id}/access",
    tag = "access",
    params(("id" = i64, Path, description = "The map")),
    responses((status = 200, body = Vec<AccessEntry>, description = "OK"), super::MapReadErrors),
)]
pub async fn list_access(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
) -> ApiResult<Vec<AccessEntry>> {
    let actor = require_actor(&state.db, &creds).await?;
    let entries = crate::maps::access::list_access(&state.db, actor, map_id).await?;
    Ok(Json(entries))
}

#[utoipa::path(
    post,
    path = "/api/maps/{id}/access/set",
    tag = "access",
    params(("id" = i64, Path, description = "The map")),
    request_body = SetAccess,
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn set_access(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(cmd): Json<SetAccess>,
) -> ApiResult<()> {
    let actor = acting_on(&state.db, &creds, map_id, cmd.map_id).await?;
    crate::maps::access::set_access(&state.db, actor, cmd).await?;
    Ok(Json(()))
}

#[utoipa::path(
    post,
    path = "/api/maps/{id}/access/revoke",
    tag = "access",
    params(("id" = i64, Path, description = "The map")),
    request_body = RevokeAccess,
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn revoke_access(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(cmd): Json<RevokeAccess>,
) -> ApiResult<()> {
    let actor = acting_on(&state.db, &creds, map_id, cmd.map_id).await?;
    crate::maps::access::revoke_access(&state.db, actor, cmd).await?;
    Ok(Json(()))
}

/// `POST /api/maps/{id}/access/transfer`, hand the map to another character on it.
#[utoipa::path(
    post,
    path = "/api/maps/{id}/access/transfer",
    tag = "access",
    params(("id" = i64, Path, description = "The map")),
    request_body = crate::maps::access::TransferOwnership,
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn transfer_ownership(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(cmd): Json<crate::maps::access::TransferOwnership>,
) -> ApiResult<()> {
    let actor = acting_on(&state.db, &creds, map_id, cmd.map_id).await?;
    crate::maps::access::transfer_ownership(&state.db, actor, cmd).await?;
    Ok(Json(()))
}

/// `POST /api/maps/{id}/share`, mint a share link, replacing any earlier one.
#[utoipa::path(
    post,
    path = "/api/maps/{id}/share",
    tag = "access",
    params(("id" = i64, Path, description = "The map")),
    responses((status = 200, body = String, description = "The new share token"), super::MapReadErrors),
)]
pub async fn rotate_share_token(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
) -> ApiResult<String> {
    let actor = require_actor(&state.db, &creds).await?;
    let token = crate::maps::map::rotate_share_token(&state.db, actor, map_id).await?;
    Ok(Json(token))
}

/// `DELETE /api/maps/{id}/share`, withdraw the share link.
#[utoipa::path(
    delete,
    path = "/api/maps/{id}/share",
    tag = "access",
    params(("id" = i64, Path, description = "The map")),
    responses((status = 200, description = "Done; the body is `null`"), super::MapReadErrors),
)]
pub async fn revoke_share_token(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
) -> ApiResult<()> {
    let actor = require_actor(&state.db, &creds).await?;
    crate::maps::map::revoke_share_token(&state.db, actor, map_id).await?;
    Ok(Json(()))
}
