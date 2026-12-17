//! Asking EVE for pilots, corporations and alliances we have not met, by name.
//!
//! What it finds is kept, so a search over our own tables afterwards has it, and so does the
//! next one to type it.

use std::time::Duration;

use sqlx::PgPool;

use crate::db::PgTokenStore;
use crate::entities::{self, EntityKind};
use crate::esi::{EsiClient, EsiError, Scope, Sso, TokenCache};

/// How many a search offers, and so how many are worth fetching.
pub const LIMIT: usize = 20;

/// ESI names at most this many ids at once.
const NAMES_AT_ONCE: usize = 1000;

/// No pilot, corporation or alliance has a lower id.
const FIRST_ID: i64 = 1_000_000;

/// Somebody is typing, so a slow ESI is not waited for.
const PATIENCE: Duration = Duration::from_secs(8);

type Ids = Vec<(EntityKind, i64)>;

/// `term` as patterns for `ilike`: anywhere, and at the start.
pub(crate) fn patterns(term: &str) -> (String, String) {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    (format!("%{escaped}%"), format!("{escaped}%"))
}

/// Look `term` up in EVE and keep what it finds of these kinds: by part of the name with one
/// of the user's characters that granted the search, else by the exact name. An id finds what
/// it belongs to. Returns whether EVE could search by part. When EVE fails, nothing is added.
pub async fn meet(
    pool: &PgPool,
    sso: &Sso,
    tokens: &TokenCache,
    esi: &EsiClient,
    user_id: i64,
    term: &str,
    kinds: &[EntityKind],
) -> sqlx::Result<bool> {
    let searchers =
        crate::identity::characters::with_scope(pool, user_id, Scope::SearchEve).await?;
    let mut by_part = !searchers.is_empty();
    // EVE takes no fewer than three letters, and no name is longer than a hundred.
    if !(3..=100).contains(&term.chars().count()) {
        return Ok(by_part);
    }
    let ask = async {
        if let Some(found) = by_id(esi, term).await {
            keep(pool, esi, &found, kinds).await;
            return Ok(());
        }
        let mut found = None;
        for id in searchers {
            let store = PgTokenStore::new(pool.clone());
            let Ok(token) = tokens.token(sso, &store, id, &[Scope::SearchEve]).await else {
                continue;
            };
            match containing(esi, &token.access_token, id, term, kinds).await {
                Ok(ids) => {
                    found = Some(ids);
                    break;
                }
                Err(err) => tracing::warn!("searching EVE by part of a name: {err}"),
            }
        }
        by_part = found.is_some();
        let found = match found {
            Some(found) => found,
            None => esi.ids_named(term).await?,
        };
        keep(pool, esi, &found, kinds).await;
        Ok::<_, EsiError>(())
    };
    match tokio::time::timeout(PATIENCE, ask).await {
        Ok(Ok(())) => {}
        Ok(Err(err)) => tracing::warn!("looking a name up in EVE: {err}"),
        Err(_) => tracing::warn!("looking a name up in EVE took too long"),
    }
    Ok(by_part)
}

/// What a typed id belongs to. `None` when it is not one, so it may still be a name.
async fn by_id(esi: &EsiClient, term: &str) -> Option<Ids> {
    let id = term.parse().ok().filter(|id| *id >= FIRST_ID)?;
    let names = esi.universe_names(&[id]).await.ok()?;
    let found: Ids = names
        .iter()
        .filter_map(|n| Some((EntityKind::from_category(&n.category)?, n.id)))
        .collect();
    (!found.is_empty()).then_some(found)
}

/// Fetch what we do not have yet. Organizations come before the pilots in them, whose row
/// only points at the ones we have.
async fn keep(pool: &PgPool, esi: &EsiClient, found: &Ids, kinds: &[EntityKind]) {
    let of = |kind: EntityKind| -> Vec<i64> {
        found
            .iter()
            .filter(|(k, _)| *k == kind && kinds.contains(&kind))
            .map(|(_, id)| *id)
            .collect()
    };
    let characters = of(EntityKind::Character);
    let mut corporations = of(EntityKind::Corporation);
    if !characters.is_empty() {
        match esi.affiliation(&characters).await {
            Ok(rows) => corporations.extend(rows.iter().map(|r| r.corporation_id)),
            Err(err) => tracing::warn!("corporations of pilots found in EVE: {err}"),
        }
    }
    let alliances = of(EntityKind::Alliance);
    entities::ensure(pool, esi, EntityKind::Alliance, &alliances).await;
    entities::ensure(pool, esi, EntityKind::Corporation, &corporations).await;
    entities::ensure(pool, esi, EntityKind::Character, &characters).await;
}

/// Those whose name contains `term`, only as many of the best matches as a search offers:
/// each still has to be fetched.
async fn containing(
    esi: &EsiClient,
    token: &str,
    character_id: i64,
    term: &str,
    kinds: &[EntityKind],
) -> Result<Ids, EsiError> {
    let mut found: Ids = futures_util::future::try_join_all(kinds.iter().map(async |kind| {
        let ids = esi.search(token, character_id, *kind, term).await?;
        Ok::<_, EsiError>(ids.into_iter().map(|id| (*kind, id)).collect::<Vec<_>>())
    }))
    .await?
    .concat();
    if found.len() <= LIMIT {
        return Ok(found);
    }
    // Pilots last: there are the most of them, so the cut falls on them.
    found.sort_by_key(|(kind, _)| match kind {
        EntityKind::Alliance => 0,
        EntityKind::Corporation => 1,
        EntityKind::Character => 2,
    });
    let ids: Vec<i64> = found
        .iter()
        .take(NAMES_AT_ONCE)
        .map(|(_, id)| *id)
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
    Ok(names
        .iter()
        .filter_map(|n| Some((EntityKind::from_category(&n.category)?, n.id)))
        .collect())
}
