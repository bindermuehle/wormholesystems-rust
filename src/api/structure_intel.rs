//! The structures a map has written down, and the viewer's own items that say whether one
//! still stands. What is shared and why is [`crate::maps::structure_intel`].

use axum::Json;
use axum::extract::{Path, Query, State};
use serde::{Deserialize, Serialize};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::ApiResult;
use super::extract::{Credentials, acting_on, require_actor, require_role_on_map};
use crate::app::AppState;
use crate::esi::entities::Structure;
use crate::maps::access::require_role;
use crate::maps::structure_intel::{
    self as intel, KnownStructure, MyAssetStructures, PublicQuery, PublicStructures,
    RemoveMapStructure, StructureFields, UpdateMapStructure,
};
use crate::maps::{Actor, Role};

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_structure_intel))
        .routes(routes!(add_structure_intel))
        .routes(routes!(update_structure_intel))
        .routes(routes!(remove_structure_intel))
        .routes(routes!(my_asset_structures))
        .routes(routes!(share_asset_structure, unshare_asset_structure))
        .routes(routes!(public_structures))
        .routes(routes!(add_public_structure))
        .routes(routes!(write_shared_structure))
}

/// A structure to write down by hand.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AddStructureBody {
    pub map_id: i64,
    pub fields: StructureFields,
    /// EVE's id, from a link copied out of its chat.
    #[serde(default)]
    #[ts(optional)]
    pub structure_id: Option<i64>,
}

/// What ESI says about the structure to the actor's own characters, if anything.
async fn ask_esi(state: &AppState, actor: Actor, structure_id: i64) -> Option<Structure> {
    crate::structures::described_to(
        &state.db,
        &state.sso,
        &state.tokens,
        &state.esi,
        actor.user_id,
        structure_id,
    )
    .await
}

/// `GET /api/maps/{id}/structure-intel`: every structure the map has written down or
/// is told of by members who share all of theirs, latest change first. Member+, like the rest of its intel.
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
/// id back. With a `structure_id` the map also hears of the caller's items in it, and gets the
/// entry it already has if there is one. Member+, and undoable.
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
    let Some(structure_id) = body.structure_id else {
        return Ok(Json(
            intel::add(&state.db, actor, map_id, body.fields).await?,
        ));
    };
    require_role(&state.db, map_id, actor.user_id, Role::Member).await?;
    let esi = ask_esi(&state, actor, structure_id).await;
    let id = intel::add_linked(
        &state.db,
        actor,
        map_id,
        structure_id,
        body.fields,
        esi.as_ref(),
    )
    .await?;
    Ok(Json(id))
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
    let linked = cmd.structure_id;
    crate::maps::run(&state.db, actor, cmd).await?;
    if let Some(structure_id) = linked {
        let esi = ask_esi(&state, actor, structure_id).await;
        intel::watch_for(&state.db, actor, map_id, structure_id, esi.as_ref()).await?;
    }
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

/// `GET /api/maps/{id}/structure-intel/public`: the structures on EVE's public list, all
/// or those in one system, and which of them this map has written down. Member+.
#[utoipa::path(
    get,
    path = "/api/maps/{id}/structure-intel/public",
    tag = "structures",
    params(("id" = i64, Path, description = "The map"), PublicQuery),
    responses((status = 200, body = PublicStructures, description = "OK"), super::MapReadErrors),
)]
pub async fn public_structures(
    State(state): State<AppState>,
    creds: Credentials,
    Path(map_id): Path<i64>,
    Query(query): Query<PublicQuery>,
) -> ApiResult<PublicStructures> {
    require_role_on_map(&state, &creds, map_id, Role::Member).await?;
    Ok(Json(intel::public(&state.db, map_id, &query).await?))
}

/// `PUT /api/maps/{id}/structure-intel/public/{structure_id}`: write a public structure down,
/// and get its entry's id back, the one there already if the map has it. Member+, and undoable.
#[utoipa::path(
    put,
    path = "/api/maps/{id}/structure-intel/public/{structure_id}",
    tag = "structures",
    params(("id" = i64, Path, description = "The map"),
           ("structure_id" = i64, Path, description = "EVE's id of the structure")),
    responses((status = 200, body = i64, description = "OK"), super::MapWriteErrors),
)]
pub async fn add_public_structure(
    State(state): State<AppState>,
    creds: Credentials,
    Path((map_id, structure_id)): Path<(i64, i64)>,
) -> ApiResult<i64> {
    let actor = require_actor(&state.db, &creds).await?;
    Ok(Json(
        intel::add_public(&state.db, actor, map_id, structure_id).await?,
    ))
}

/// `PUT /api/maps/{id}/structure-intel/shared/{structure_id}`: write something about a
/// structure the map only has because members share all of theirs, and get its entry's id back.
/// A 409 when somebody else just did. Member+, and undoable.
#[utoipa::path(
    put,
    path = "/api/maps/{id}/structure-intel/shared/{structure_id}",
    tag = "structures",
    params(("id" = i64, Path, description = "The map"),
           ("structure_id" = i64, Path, description = "EVE's id of the structure")),
    request_body = StructureFields,
    responses((status = 200, body = i64, description = "OK"), super::MapWriteErrors),
)]
pub async fn write_shared_structure(
    State(state): State<AppState>,
    creds: Credentials,
    Path((map_id, structure_id)): Path<(i64, i64)>,
    Json(fields): Json<StructureFields>,
) -> ApiResult<i64> {
    let actor = require_actor(&state.db, &creds).await?;
    Ok(Json(
        intel::write_shared(&state.db, actor, map_id, structure_id, fields).await?,
    ))
}
