//! Finding a corporation or alliance by name or ticker, for picking one.
//!
//! What we have met is in the database, which is quick enough to ask on every keystroke.
//! What we have not is looked up in EVE and kept, so the next search finds it here.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::db::PgTokenStore;
use crate::entities::{self, EntityKind};
use crate::esi::{EsiClient, EsiError, Scope, Sso, TokenCache};
use crate::maps::text_enum;

/// How many a search offers.
const LIMIT: usize = 20;

/// ESI names at most this many ids at once.
const NAMES_AT_ONCE: usize = 1000;

/// Somebody is typing, so a slow ESI is not waited for.
const PATIENCE: Duration = Duration::from_secs(8);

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
    let pattern = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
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
        format!("%{pattern}%"),
        format!("{pattern}%"),
        term,
        i64::try_from(LIMIT).unwrap_or(i64::MAX),
    )
    .fetch_all(pool)
    .await
}

/// [`search`], after asking EVE for what we have not met: by part of the name with one of the
/// user's characters that granted it, else for the exact name. When EVE fails, the answer is
/// what we know.
pub async fn lookup(
    pool: &PgPool,
    sso: &Sso,
    tokens: &TokenCache,
    esi: &EsiClient,
    user_id: i64,
    term: &str,
) -> sqlx::Result<OrganizationLookup> {
    let term = term.trim();
    let searchers =
        crate::identity::characters::with_scope(pool, user_id, Scope::SearchEve).await?;
    let mut by_part = !searchers.is_empty();
    // EVE takes no fewer than three letters, and no name is longer than a hundred.
    if (3..=100).contains(&term.chars().count()) {
        let ask = async {
            let mut found = None;
            for id in searchers {
                let store = PgTokenStore::new(pool.clone());
                let Ok(token) = tokens.token(sso, &store, id, &[Scope::SearchEve]).await else {
                    continue;
                };
                match containing(esi, &token.access_token, id, term).await {
                    Ok(ids) => {
                        found = Some(ids);
                        break;
                    }
                    Err(err) => tracing::warn!("searching EVE for an organization: {err}"),
                }
            }
            by_part = found.is_some();
            let (corporations, alliances) = match found {
                Some(found) => found,
                None => esi.ids_named(term).await?,
            };
            tokio::join!(
                entities::ensure(pool, esi, EntityKind::Corporation, &corporations),
                entities::ensure(pool, esi, EntityKind::Alliance, &alliances),
            );
            Ok::<_, EsiError>(())
        };
        match tokio::time::timeout(PATIENCE, ask).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => tracing::warn!("looking an organization up in EVE: {err}"),
            Err(_) => tracing::warn!("looking an organization up in EVE took too long"),
        }
    }
    Ok(OrganizationLookup {
        organizations: search(pool, term).await?,
        by_part,
    })
}

/// The ids of the corporations and the alliances whose name contains `term`, only as many of
/// the best matches as a search offers: each still has to be fetched for its ticker.
async fn containing(
    esi: &EsiClient,
    token: &str,
    character_id: i64,
    term: &str,
) -> Result<(Vec<i64>, Vec<i64>), EsiError> {
    let (corporations, alliances) = tokio::try_join!(
        esi.search(token, character_id, OrganizationKind::Corporation, term),
        esi.search(token, character_id, OrganizationKind::Alliance, term),
    )?;
    if corporations.len() + alliances.len() <= LIMIT {
        return Ok((corporations, alliances));
    }
    // Alliances first: there are few, so the cut never falls on them.
    let ids: Vec<i64> = alliances
        .into_iter()
        .chain(corporations)
        .take(NAMES_AT_ONCE)
        .collect();
    let mut names = esi.universe_names(&ids).await?;
    let wanted = term.to_lowercase();
    names.sort_by_cached_key(|n| {
        let name = n.name.to_lowercase();
        (
            name != wanted,
            !name.starts_with(&wanted),
            name.chars().count(),
        )
    });
    names.truncate(LIMIT);
    let of = |category: &str| {
        names
            .iter()
            .filter(|n| n.category == category)
            .map(|n| n.id)
            .collect()
    };
    Ok((of("corporation"), of("alliance")))
}
