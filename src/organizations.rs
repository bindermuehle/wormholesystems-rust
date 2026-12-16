//! Finding a corporation or alliance by name or ticker, for picking one.
//!
//! What we have met is in the database, which is quick enough to ask on every keystroke.
//! What we have not is looked up in EVE and kept ([`crate::eve_search`]).

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::entities::EntityKind;
use crate::esi::{EsiClient, Sso, TokenCache};
use crate::eve_search::{self, LIMIT};
use crate::maps::text_enum;

text_enum! {
    pub enum OrganizationKind as "text" {
        Corporation => "corporation",
        Alliance => "alliance",
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema,
)]
#[ts(export)]
pub struct OrganizationRef {
    pub kind: OrganizationKind,
    pub id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct Organization {
    pub kind: OrganizationKind,
    pub id: i64,
    pub name: String,
    pub ticker: String,
    /// The alliance a corporation is in.
    pub alliance_id: Option<i64>,
    pub alliance: Option<String>,
}

/// What EVE had to add to a search.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct OrganizationLookup {
    /// Everything that matches by now, best first.
    pub organizations: Vec<Organization>,
    /// Whether EVE could search by part of a name, which takes a character that granted it.
    /// Otherwise it was only asked for this exact name.
    pub by_part: bool,
}

/// Corporations and alliances we know whose name or ticker contains `term`: the exact ones
/// first, then those beginning with it. NPC corporations are left out.
pub async fn search(pool: &PgPool, term: &str) -> sqlx::Result<Vec<Organization>> {
    let term = term.trim();
    if term.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let (contains, prefix) = eve_search::patterns(term);
    sqlx::query_as!(
        Organization,
        r#"select o.kind as "kind!: OrganizationKind", o.id as "id!", o.name as "name!",
                  o.ticker as "ticker!", o.alliance_id, a.name as "alliance?"
           from (
               select 'alliance' as kind, id, name, ticker, null::bigint as alliance_id
               from alliances where name ilike $1 or ticker ilike $1
               union all
               select 'corporation', id, name, ticker, alliance_id
               from corporations where (name ilike $1 or ticker ilike $1) and id >= 2000000
           ) o
           left join alliances a on a.id = o.alliance_id
           order by (lower(o.name) = lower($3) or lower(o.ticker) = lower($3)) desc,
                    (o.name ilike $2) desc, (o.ticker ilike $2) desc,
                    length(o.name), o.name, o.kind
           limit $4"#,
        contains,
        prefix,
        term,
        i64::try_from(LIMIT).unwrap_or(i64::MAX),
    )
    .fetch_all(pool)
    .await
}

/// [`search`], after asking EVE for what we have not met.
pub async fn lookup(
    pool: &PgPool,
    sso: &Sso,
    tokens: &TokenCache,
    esi: &EsiClient,
    user_id: i64,
    term: &str,
) -> sqlx::Result<OrganizationLookup> {
    let term = term.trim();
    let kinds = [EntityKind::Corporation, EntityKind::Alliance];
    let by_part = eve_search::meet(pool, sso, tokens, esi, user_id, term, &kinds).await?;
    Ok(OrganizationLookup {
        organizations: search(pool, term).await?,
        by_part,
    })
}
