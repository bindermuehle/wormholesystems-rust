//! The structures a map has written down, and the viewer's own items that say whether one
//! still stands. What is shared and why is [`crate::maps::structure_intel`].

use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::ApiResult;
use super::extract::{Credentials, acting_on, require_actor, require_role_on_map};
use crate::app::AppState;
use crate::maps::Role;
use crate::maps::structure_intel::{
    self as intel, KnownStructure, MyAssetStructures, RemoveMapStructure, StructureFields,
    UpdateMapStructure,
};

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_structure_intel))
        .routes(routes!(add_structure_intel))
        .routes(routes!(update_structure_intel))
        .routes(routes!(remove_structure_intel))
        .routes(routes!(my_asset_structures))
        .routes(routes!(share_asset_structure, unshare_asset_structure))
}

/// A structure to write down by hand.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AddStructureBody {
    pub map_id: i64,
    pub fields: StructureFields,
}

/// `GET /api/maps/{id}/structure-intel`: every structure the map has written down, latest
/// change first. Member+, like the rest of its intel.
#[utoipa::path(
    get,
    path = "/api/maps/{id}/structure-intel",
    tag = "structures",
    params(("id" = i64, Path, description = "The map")),
    responses((status = 200, body = Vec<KnownStructure>, description = "OK"), super::MapReadErrors),
)]
pub async fn list_structure_intel(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
) -> ApiResult<Vec<KnownStructure>> {
    let actor = require_role_on_map(&state, &creds, map_id, Role::Member).await?;
    Ok(Json(intel::list(&state.db, map_id, actor.user_id).await?))
}

/// `POST /api/maps/{id}/structure-intel/add`: write a structure down by hand, and get its
/// id back. Member+, and undoable.
#[utoipa::path(
    post,
    path = "/api/maps/{id}/structure-intel/add",
    tag = "structures",
    params(("id" = i64, Path, description = "The map")),
    request_body = AddStructureBody,
    responses((status = 200, body = i64, description = "OK"), super::MapWriteErrors),
)]
pub async fn add_structure_intel(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(body): Json<AddStructureBody>,
) -> ApiResult<i64> {
    let actor = acting_on(&state.db, &creds, map_id, body.map_id).await?;
    Ok(Json(
        intel::add(&state.db, actor, map_id, body.fields).await?,
    ))
}

/// `POST /api/maps/{id}/structure-intel/update`: replace what is written about a
/// structure. Member+, and undoable.
#[utoipa::path(
    post,
    path = "/api/maps/{id}/structure-intel/update",
    tag = "structures",
    params(("id" = i64, Path, description = "The map")),
    request_body = UpdateMapStructure,
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn update_structure_intel(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(cmd): Json<UpdateMapStructure>,
) -> ApiResult<()> {
    let actor = acting_on(&state.db, &creds, map_id, cmd.map_id).await?;
    crate::maps::run(&state.db, actor, cmd).await?;
    Ok(Json(()))
}

/// `POST /api/maps/{id}/structure-intel/remove`: take a structure off the list. Member+,
/// and undoable.
#[utoipa::path(
    post,
    path = "/api/maps/{id}/structure-intel/remove",
    tag = "structures",
    params(("id" = i64, Path, description = "The map")),
    request_body = RemoveMapStructure,
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn remove_structure_intel(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Json(cmd): Json<RemoveMapStructure>,
) -> ApiResult<()> {
    let actor = acting_on(&state.db, &creds, map_id, cmd.map_id).await?;
    crate::maps::run(&state.db, actor, cmd).await?;
    Ok(Json(()))
}

/// `GET /api/maps/{id}/structure-intel/mine`: the structures the caller's own characters
/// have items in, and which of them this map has been told about. Nobody else gets to see
/// this list. Member+.
#[utoipa::path(
    get,
    path = "/api/maps/{id}/structure-intel/mine",
    tag = "structures",
    params(("id" = i64, Path, description = "The map")),
    responses((status = 200, body = MyAssetStructures, description = "OK"), super::MapReadErrors),
)]
pub async fn my_asset_structures(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
) -> ApiResult<MyAssetStructures> {
    let actor = require_role_on_map(&state, &creds, map_id, Role::Member).await?;
    Ok(Json(intel::mine(&state.db, map_id, actor.user_id).await?))
}

/// `PUT /api/maps/{id}/structure-intel/mine/{structure_id}`: tell the map about a structure
/// the caller has items in, and get its entry's id back. Member+.
#[utoipa::path(
    put,
    path = "/api/maps/{id}/structure-intel/mine/{structure_id}",
    tag = "structures",
    params(("id" = i64, Path, description = "The map"),
           ("structure_id" = i64, Path, description = "EVE's id of the structure")),
    responses((status = 200, body = i64, description = "OK"), super::MapWriteErrors),
)]
pub async fn share_asset_structure(
    State(state): State<AppState>,
    creds: Credentials,
    Path((map_id, structure_id)): Path<(i64, i64)>,
) -> ApiResult<i64> {
    let actor = require_actor(&state.db, &creds).await?;
    Ok(Json(
        intel::seed(&state.db, actor, map_id, structure_id).await?,
    ))
}

/// `DELETE /api/maps/{id}/structure-intel/mine/{structure_id}`: stop telling the map. What
/// it has written about the structure stays.
#[utoipa::path(
    delete,
    path = "/api/maps/{id}/structure-intel/mine/{structure_id}",
    tag = "structures",
    params(("id" = i64, Path, description = "The map"),
           ("structure_id" = i64, Path, description = "EVE's id of the structure")),
    responses((status = 200, description = "Done; the body is `null`"), super::MapWriteErrors),
)]
pub async fn unshare_asset_structure(
    State(state): State<AppState>,
    creds: Credentials,
    Path((map_id, structure_id)): Path<(i64, i64)>,
) -> ApiResult<()> {
    let actor = require_actor(&state.db, &creds).await?;
    intel::unseed(&state.db, actor, map_id, structure_id).await?;
    Ok(Json(()))
}
