//! Reading where pilots have items, to know which structures still stand. See
//! [processes.md](../docs/processes.md#asset-watch).
//!
//! Leave one item in an enemy structure and it stays on your asset list for as long as the
//! structure does, whoever is allowed to dock. So for every character who granted the asset
//! permission this reads the list once an hour (ESI caches it that long) and keeps the ids
//! of the player structures on it, with a few item ids each. What the items are, how many
//! and what they are worth is dropped unread.
//!
//! When a structure is no longer on the list, those item ids say why: moved by their owner,
//! sent to asset safety, or gone.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::db::PgTokenStore;
use crate::entities::{self, EntityKind};
use crate::esi::entities::Structure;
use crate::esi::{Asset, EsiClient, EsiError, Scope, Sso, TokenCache};
use crate::maps::structure_intel::SightingState;
use crate::pilots::structures::{Backoff, wait};
use crate::realtime::MapEvent;
use crate::server_status::ServerWatch;

/// How often to look for something due. A permission just granted is read within this.
const TICK: Duration = Duration::from_secs(60);
/// ESI caches a character's assets for an hour.
const ASSETS_EVERY: Duration = Duration::from_secs(60 * 60 + 5);
/// After a failure that may pass.
const RETRY: Duration = Duration::from_mins(10);
/// After ESI refused the character outright.
const REFUSED: Duration = Duration::from_hours(6);
/// Items remembered per structure, enough to survive one being used up.
const WITNESSES: usize = 10;
/// Ids from here on are things in space or somebody's items. Stations are far below.
const FIRST_SPAWNED: i64 = 1_000_000_000_000;

/// Where an item can lie directly in a player structure. Anything else whose location is
/// not one of the character's own items (a corporation's container, a customs office's
/// bay) is not a hangar we know how to read.
fn is_hangar(flag: &str) -> bool {
    matches!(flag, "Hangar" | "Deliveries" | "CapsuleerDeliveries")
}

/// The player structures an asset list has items in, with a few of the items in each.
fn structures_in(assets: &[Asset]) -> HashMap<i64, Vec<i64>> {
    let own: HashSet<i64> = assets.iter().map(|a| a.item_id).collect();
    let mut found: HashMap<i64, Vec<i64>> = HashMap::new();
    for asset in assets {
        let in_structure = asset.location_id >= FIRST_SPAWNED
            && matches!(asset.location_type.as_str(), "item" | "other")
            && is_hangar(&asset.location_flag)
            && !own.contains(&asset.location_id);
        if in_structure {
            found
                .entry(asset.location_id)
                .or_default()
                .push(asset.item_id);
        }
    }
    for items in found.values_mut() {
        // The lowest ids rather than the first listed, so the same ones are kept each time.
        items.sort_unstable();
        items.truncate(WITNESSES);
    }
    found
}

/// Whether an item went to asset safety. That wraps what it took, so the flag may be on
/// whatever the item is in.
fn in_safety(asset: &Asset, by_id: &HashMap<i64, &Asset>) -> bool {
    let mut asset = asset;
    for _ in 0..8 {
        if asset.location_flag == "AssetSafety" {
            return true;
        }
        match by_id.get(&asset.location_id) {
            Some(outer) => asset = outer,
            None => return false,
        }
    }
    false
}

/// What became of items that are no longer in the structure they were left in.
///
/// One the owner still has elsewhere means they were there to move it, so the rest being
/// gone says nothing about the structure.
///
/// Vanished is the weakest of the three: a ship that undocked and was lost within the hour
/// looks the same. An item that nobody flies or uses up is what makes it mean something.
fn fate(items: &[i64], assets: &[Asset]) -> SightingState {
    let by_id: HashMap<i64, &Asset> = assets.iter().map(|a| (a.item_id, a)).collect();
    let left: Vec<&Asset> = items
        .iter()
        .filter_map(|id| by_id.get(id).copied())
        .collect();
    if left.iter().any(|a| in_safety(a, &by_id)) {
        SightingState::AssetSafety
    } else if left.is_empty() {
        SightingState::Vanished
    } else {
        SightingState::Moved
    }
}

/// Everything a pass needs.
#[derive(Debug)]
pub struct Watch {
    pub pool: PgPool,
    pub sso: Arc<Sso>,
    pub tokens: Arc<TokenCache>,
    pub esi: EsiClient,
    /// When each character is next worth asking. In memory only: after a restart everyone
    /// is asked once, and ESI answers from its cache.
    due: Mutex<HashMap<i64, Instant>>,
    names: Backoff,
}

impl Watch {
    pub fn new(pool: PgPool, sso: Arc<Sso>, tokens: Arc<TokenCache>, esi: EsiClient) -> Watch {
        Watch {
            pool,
            sso,
            tokens,
            esi,
            due: Mutex::default(),
            names: Backoff::default(),
        }
    }

    /// One pass: read the assets of every character that is due.
    pub async fn pass(&self) -> sqlx::Result<()> {
        let characters = readers(&self.pool).await?;
        self.due
            .lock()
            .expect("asset watch lock")
            .retain(|id, _| characters.contains(id));
        for character_id in characters {
            let due = self
                .due
                .lock()
                .expect("asset watch lock")
                .get(&character_id)
                .is_none_or(|at| *at <= Instant::now());
            if !due {
                continue;
            }
            let wait = self.read(character_id).await;
            self.due
                .lock()
                .expect("asset watch lock")
                .insert(character_id, Instant::now() + wait);
        }
        Ok(())
    }

    /// The character's access token, if it still carries `scope`.
    async fn token(&self, character_id: i64, scope: Scope) -> Option<String> {
        let store = PgTokenStore::new(self.pool.clone());
        match self
            .tokens
            .token(&self.sso, &store, character_id, &[scope])
            .await
        {
            Ok(token) if token.has_scope(scope) => Some(token.access_token),
            Ok(_) => None,
            Err(err) => {
                tracing::debug!("asset watch: no token for {character_id}: {err}");
                None
            }
        }
    }

    /// Read one character's assets. Returns how long to leave them alone.
    async fn read(&self, character_id: i64) -> Duration {
        let Some(token) = self.token(character_id, Scope::ReadAssets).await else {
            return RETRY;
        };
        let assets = match self.esi.character_assets(&token, character_id).await {
            Ok(assets) => assets,
            Err(EsiError::Api {
                status: 401 | 403, ..
            }) => return REFUSED,
            // Half a list would read as structures lost, so it is all of it or nothing.
            Err(err) => {
                tracing::debug!("asset watch: assets of {character_id}: {err}");
                return RETRY;
            }
        };
        let found = structures_in(&assets);
        if let Err(err) = store(&self.pool, character_id, &found, &assets).await {
            tracing::error!("asset watch: storing structures of {character_id}: {err}");
            return RETRY;
        }
        self.name(character_id, found.into_keys().collect()).await;
        match maps_told_by(&self.pool, character_id).await {
            Ok(map_ids) => {
                for map_id in map_ids {
                    crate::realtime::hub().publish(MapEvent::StructuresChanged { map_id });
                }
            }
            Err(err) => tracing::error!("asset watch: maps of {character_id}: {err}"),
        }
        ASSETS_EVERY
    }

    /// Ask what the structures are, with the character's own access and for them alone. ESI
    /// only tells those on the access list, so being refused is the normal case behind enemy
    /// lines, also for one that somebody else here was told about.
    async fn name(&self, character_id: i64, mut structures: Vec<i64>) {
        structures.retain(|id| self.names.due(*id, character_id));
        if structures.is_empty() {
            return;
        }
        let Some(token) = self.token(character_id, Scope::ReadStructures).await else {
            return;
        };
        for id in structures {
            let wait = match self.name_one(&token, character_id, id).await {
                Ok(()) => wait::NAMED,
                Err(NameError::Esi(EsiError::Api {
                    status: 403 | 404, ..
                })) => wait::REFUSED,
                Err(NameError::Esi(EsiError::Backoff(_))) => return,
                Err(err) => {
                    tracing::debug!("asset watch: naming structure {id}: {err}");
                    wait::FAILED
                }
            };
            self.names.wait(id, character_id, wait);
        }
    }

    async fn name_one(&self, token: &str, character_id: i64, id: i64) -> Result<(), NameError> {
        if is_described(&self.pool, character_id, id).await? {
            return Ok(());
        }
        let structure = self.esi.structure(token, id).await?;
        // The owner is only stored when we have the corporation, and an enemy's often is
        // one nobody here has met.
        entities::ensure(
            &self.pool,
            &self.esi,
            EntityKind::Corporation,
            &[structure.owner_id],
        )
        .await;
        describe(&self.pool, character_id, id, &structure).await?;
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
enum NameError {
    #[error(transparent)]
    Esi(#[from] EsiError),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

/// Spawn the watch. Returns immediately; the loop runs for the process lifetime.
pub fn start(watch: Watch, server: ServerWatch) {
    let watch = Arc::new(watch);
    crate::background::spawn_every("asset watch", TICK, move || {
        let (watch, server) = (Arc::clone(&watch), server.clone());
        async move {
            if server.should_poll() {
                watch.pass().await?;
            }
            Ok::<_, sqlx::Error>(())
        }
    });
}

/// Every character who granted the asset permission and whose token still works.
async fn readers(pool: &PgPool) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar!(
        "select distinct t.character_id
         from esi_tokens t
         join characters c on c.id = t.character_id and c.user_id is not null
         join esi_token_scopes ts on ts.token_id = t.id
         join esi_scopes s on s.id = ts.scope_id
         where s.name = $1 and t.rejected_at is null
         order by t.character_id",
        Scope::ReadAssets.as_str(),
    )
    .fetch_all(pool)
    .await
}

/// Note what a character's asset list says: which structures it has items in, and what
/// became of the ones it no longer does.
async fn store(
    pool: &PgPool,
    character_id: i64,
    found: &HashMap<i64, Vec<i64>>,
    assets: &[Asset],
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    let ids: Vec<i64> = found.keys().copied().collect();
    for (structure_id, items) in found {
        sqlx::query!(
            "insert into asset_structures (character_id, structure_id, item_ids)
             values ($1, $2, $3)
             on conflict (character_id, structure_id) do update set
                 item_ids = excluded.item_ids, last_seen_at = now(),
                 missing_at = null, missing = null",
            character_id,
            structure_id,
            items,
        )
        .execute(&mut *tx)
        .await?;
    }
    let left = sqlx::query!(
        "select structure_id, item_ids from asset_structures
         where character_id = $1 and structure_id <> all($2) and missing_at is null",
        character_id,
        &ids,
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in left {
        sqlx::query!(
            "update asset_structures set missing_at = now(), missing = $3
             where character_id = $1 and structure_id = $2",
            character_id,
            row.structure_id,
            fate(&row.item_ids, assets).as_str(),
        )
        .execute(&mut *tx)
        .await?;
    }
    // Docking somewhere puts the ship on the list, and undocking takes it off again. Unless
    // a map was told about the structure, or has written something about one its pilot shares
    // with all of theirs, that is not worth remembering.
    sqlx::query!(
        "delete from asset_structures a
         where a.character_id = $1 and a.missing = 'moved'
           and not exists (
               select 1 from map_structure_seeds s
               where s.character_id = a.character_id and s.structure_id = a.structure_id)
           and not exists (
               select 1 from map_asset_sharers sh
               join map_structures m on m.map_id = sh.map_id
               where sh.character_id = a.character_id and m.structure_id = a.structure_id)",
        character_id,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "insert into asset_reads (character_id) values ($1)
         on conflict (character_id) do update set read_at = now()",
        character_id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Whether ESI described the structure to this character recently enough. Older than a week
/// is asked again, since owners rename their structures.
async fn is_described(pool: &PgPool, character_id: i64, id: i64) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"select exists(
               select 1 from asset_structures
               where character_id = $1 and structure_id = $2
                 and described_at > now() - interval '7 days'
           ) as "described!""#,
        character_id,
        id,
    )
    .fetch_one(pool)
    .await
}

/// Keep what ESI told this character about a structure, for them and for the maps they told
/// of it and still have access to. A system, type or owner we do not have is left out.
async fn describe(
    pool: &PgPool,
    character_id: i64,
    id: i64,
    structure: &Structure,
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query!(
        "update asset_structures
         set name = $3, solar_system_id = (select id from solar_systems where id = $4),
             type_id = (select id from types where id = $5),
             owner_corporation_id = (select id from corporations where id = $6),
             described_at = now()
         where character_id = $1 and structure_id = $2",
        character_id,
        id,
        structure.name,
        structure.solar_system_id,
        structure.type_id,
        structure.owner_id,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "insert into map_structure_facts
             (map_id, structure_id, name, solar_system_id, type_id, owner_corporation_id,
              described_at)
         select s.map_id, a.structure_id, a.name, a.solar_system_id, a.type_id,
                a.owner_corporation_id, a.described_at
         from asset_structures a
         join characters c on c.id = a.character_id
         join map_structure_seeds s on s.character_id = a.character_id
                                   and s.structure_id = a.structure_id
         join map_user_roles r on r.map_id = s.map_id and r.user_id = c.user_id
         where a.character_id = $1 and a.structure_id = $2
         on conflict (map_id, structure_id) do update set
             name = excluded.name, solar_system_id = excluded.solar_system_id,
             type_id = excluded.type_id, owner_corporation_id = excluded.owner_corporation_id,
             described_at = excluded.described_at",
        character_id,
        id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// The maps, tabs included, that know of a structure through this character's items.
async fn maps_told_by(pool: &PgPool, character_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar!(
        r#"select m.id as "id!" from maps m
           where exists (select 1 from map_structure_seeds s
                         where s.character_id = $1 and s.map_id = coalesce(m.parent_id, m.id))
              or exists (select 1 from map_asset_sharers sh
                         where sh.character_id = $1 and sh.map_id = coalesce(m.parent_id, m.id))"#,
        character_id,
    )
    .fetch_all(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRUCTURE: i64 = 1_040_000_000_001;

    fn asset(item_id: i64, location_id: i64, flag: &str) -> Asset {
        Asset {
            item_id,
            location_id,
            location_type: if location_id < FIRST_SPAWNED {
                "station".into()
            } else {
                "item".into()
            },
            location_flag: flag.into(),
        }
    }

    const ITEM: i64 = 1_050_000_000_001;
    const SHIP: i64 = 1_050_000_000_002;

    #[test]
    fn only_what_lies_in_a_hangar_of_a_structure_counts() {
        let assets = [
            asset(ITEM, STRUCTURE, "Hangar"),
            asset(SHIP, STRUCTURE, "Hangar"),
            // Fitted to and carried by the ship above: in an item of their own.
            asset(3, SHIP, "HiSlot0"),
            asset(4, SHIP, "Cargo"),
            // An NPC station, and a ship out in space.
            asset(5, 60_003_760, "Hangar"),
            // Somebody else's container.
            asset(6, 1_060_000_000_000, "Unlocked"),
        ];
        let found = structures_in(&assets);
        assert_eq!(found.len(), 1);
        assert_eq!(found[&STRUCTURE], vec![ITEM, SHIP]);
    }

    #[test]
    fn the_items_say_what_became_of_the_structure() {
        // Moved, even with the other one used up or sold.
        let moved = [asset(ITEM, 60_003_760, "Hangar")];
        assert_eq!(fate(&[ITEM, SHIP], &moved), SightingState::Moved);
        // Asset safety puts them in a wrap, which is what carries the flag.
        let wrapped = [asset(9, 2004, "AssetSafety"), asset(ITEM, 9, "Unlocked")];
        assert_eq!(fate(&[ITEM], &wrapped), SightingState::AssetSafety);
        assert_eq!(
            fate(&[ITEM], &[asset(7, 60_003_760, "Hangar")]),
            SightingState::Vanished
        );
    }
}
