//! Searching corporations and alliances, for picking one.

use axum::Json;
use axum::extract::{Query, State};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::ApiResult;
use super::extract::{Credentials, require_actor};
use super::reference::SearchQuery;
use crate::app::AppState;
use crate::organizations::{self, Organization, OrganizationLookup};

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search_organizations))
        .routes(routes!(lookup_organizations))
}

/// `GET /api/organizations/search?q=`: the player corporations and alliances the app knows
/// whose name or ticker contains it, best match first. Fast enough for every keystroke.
#[utoipa::path(
    get,
    path = "/api/organizations/search",
    tag = "reference",
    params(SearchQuery),
    responses((status = 200, body = Vec<Organization>, description = "OK"), super::AuthedErrors),
)]
pub async fn search_organizations(
    State(state): State<AppState>,
    creds: Credentials,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<Organization>> {
    require_actor(&state.db, &creds).await?;
    Ok(Json(organizations::search(&state.db, &query.q).await?))
}

/// `GET /api/organizations/lookup?q=`: the same search after asking EVE for the ones the app
/// does not know yet. By part of a name if one of the caller's characters granted
/// `esi-search.search_structures.v1`, otherwise only for this exact name. From three letters.
#[utoipa::path(
    get,
    path = "/api/organizations/lookup",
    tag = "reference",
    params(SearchQuery),
    responses((status = 200, body = OrganizationLookup, description = "OK"), super::AuthedErrors),
)]
pub async fn lookup_organizations(
    State(state): State<AppState>,
    creds: Credentials,
    Query(query): Query<SearchQuery>,
) -> ApiResult<OrganizationLookup> {
    let actor = require_actor(&state.db, &creds).await?;
    Ok(Json(
        organizations::lookup(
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
