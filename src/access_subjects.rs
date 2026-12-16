//! Finding a pilot, corporation or alliance to grant access to a map.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::entities::EntityKind;
use crate::esi::{EsiClient, Sso, TokenCache};
use crate::eve_search::{self, LIMIT};
use crate::maps::SubjectType;

/// Someone access can be granted to.
#[derive(Clone, Debug, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AccessSubject {
    pub subject_type: SubjectType,
    pub subject_id: i64,
    pub name: String,
    pub ticker: Option<String>,
    /// What tells two alike apart: a pilot's corporation, a corporation's alliance.
    pub member_of: Option<String>,
}

/// What EVE had to add to a search.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS, utoipa::ToSchema)]
#[ts(export)]
pub struct AccessSubjectLookup {
    /// Everything that matches by now, best first.
    pub subjects: Vec<AccessSubject>,
    /// Whether EVE could search by part of a name, which takes a character that granted it.
    /// Otherwise it was only asked for this exact name.
    pub by_part: bool,
}

/// Everyone we know whose name or ticker contains `term`, or whose id it is: the exact ones
/// first, then those beginning with it.
pub async fn search(pool: &PgPool, term: &str) -> sqlx::Result<Vec<AccessSubject>> {
    let term = term.trim();
    if term.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let (contains, prefix) = eve_search::patterns(term);
    sqlx::query_as!(
        AccessSubject,
        // The `!` overrides restate what the source tables guarantee: sqlx cannot see
        // through the union and widens every column to nullable.
        r#"select s.kind as "subject_type!: SubjectType", s.id as "subject_id!",
                  s.name as "name!", s.ticker, coalesce(co.name, al.name) as member_of
           from (
               select 'character' as kind, id, name, null::text as ticker,
                      corporation_id, null::bigint as alliance_id
               from characters where name ilike $1 or id = $4
               union all
               select 'corporation', id, name, ticker, null, alliance_id
               from corporations where name ilike $1 or ticker ilike $1 or id = $4
               union all
               select 'alliance', id, name, ticker, null, null
               from alliances where name ilike $1 or ticker ilike $1 or id = $4
           ) s
           left join corporations co on co.id = s.corporation_id
           left join alliances al on al.id = s.alliance_id
           order by coalesce(s.id = $4, false) desc,
                    (lower(s.name) = lower($3) or coalesce(lower(s.ticker) = lower($3), false)) desc,
                    (s.name ilike $2) desc, length(s.name), s.name, s.kind
           limit $5"#,
        contains,
        prefix,
        term,
        term.parse::<i64>().ok(),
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
) -> sqlx::Result<AccessSubjectLookup> {
    let term = term.trim();
    let kinds = [
        EntityKind::Character,
        EntityKind::Corporation,
        EntityKind::Alliance,
    ];
    let by_part = eve_search::meet(pool, sso, tokens, esi, user_id, term, &kinds).await?;
    Ok(AccessSubjectLookup {
        subjects: search(pool, term).await?,
        by_part,
    })
}
